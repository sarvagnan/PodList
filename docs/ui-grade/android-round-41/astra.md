| Calibration before PodList | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things · 02-project-headings.png | 9.1 | 9.3 | 9.2 | 8.2 | 8.6 | 8.9 | 8.6 |
| BBEdit · 30-settings-menus-and-shortcuts.png | 7.6 | 7.3 | 8.0 | 6.9 | 6.0 | 7.0 | 7.6 |

# PodList Android · round 41 · Astra

I opened both originals first. Things' roughly 28 pt task rhythm, aligned checkboxes and blue section names make scanning effortless, though some auxiliary marks fade away. BBEdit packs commands into roughly 20 pt rows alongside a much looser sidebar. The command and shortcut columns work well. The varied detail icons, faint click-to-set affordance and abbreviated names cost it. No prior PodList scores surfaced in my context. I ignored startup material and consulted no other PodList reviews, issues or history.

## Frame

- **Task.** A listener finds an Episode, places it in a Playlist, plays or resumes it and recovers from mistakes.
- **Audience.** Newcomers and regular listeners, including people listening one-handed, keyboard users and people who manage a private server.
- **Targets.** Android phone, tablet and book-style foldable.
- **Era.** Current build, same 0.1.0 debug APK, SHA-256 `1dc39867166973c7974f272b614f72b4a8d0802da9ea1c070ebcd1e248046a87`, frozen tree based on `86a7c561`. Compile SDK 37.2, target 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. Android 17 API 37 APKsim for settled content, Android 16 API 36 Google APIs x86_64 SwiftShader emulators for platform behavior. English, gesture navigation. Material 3 is appropriate. Expressive styling is optional.
- **Posture.** Sovereign browsing and queue management, transient controls and long periods of background listening.
- **Nearest exemplar.** Things is the closer craft comparison for sorting a queue, BBEdit for the density of settings. The interaction standard is Android. I used the local UI_Guidelines project at `0c0e8dd`.
- **Character and owner decisions.** Keep Views, Playlists and Library as three equal destinations, blue as the action color, and art-led players without visible show or Episode names. The modest surfaces and prominent skip intervals make the controls easy to find. Cover recognition carries much of the burden of saying what will play. The full spoken identity matters especially here.

**Android comparisons.** I opened the following gallery images under `published/`. Gallery dimensions and comparison ratios here are credited to Sol's example grades. There is no matched current Google podcast client on the same OS in this evidence.

| Aspect | Closest task and difference |
|---|---|
| Typography | `android-phone/niagara/02-home-plum.jpg` keeps a regular label axis around x262 at about 140 px pitch. PodList uses two weights and a second line to distinguish title, show and position. A bare launcher rhythm would lose necessary information. |
| Hierarchy | `android-tablet/google-calendar/02-week-with-month-pane.jpg` gives about 69% to the working week. PodList keeps its directory readily available but spends only 44% of the full width on the actual Name input. |
| Spacing | `android-phone/buzzkill/01-pick-action-top.jpg` spends about 331 px per explanatory card. PodList gets more choices into Trim silence by sharing one explanation and using compact, aligned options. Pixel counts describe each original, not equal physical units. |
| Color | BuzzKill's secondary text around 5.20:1 is less distinct than PodList's light metadata at 8.86:1. The thin progress marks here also hold up better than Calendar's faint grid. |
| Iconography | Niagara's isolated logos ask for recognition. PodList has a similar risk in the mini player. Numeric skip arrows and labeled destinations work without that learned association. |
| Consistency | `android-tablet/solid-explorer/02-view-options-panel.png` contains options in a bounded panel while obscuring a column. PodList contains the choice sheet well, then sometimes obscures a neighboring value with its confirmation. |
| Clarity | `android-foldable/google-calendar/01-month-with-event-detail.jpg` gives each pane about 46% but leaves the originating date hard to find. PodList marks the chosen podcast with both a bar and a fill. Its large-type split makes individual titles expensive to scan. |
| Platform fit | Both Calendar layouts use context alongside detail. PodList also converts the directory to a stack at compact widths and separates controls across a fold. Only PodList's emulator sequences establish its behavior here. |

## Flows and measurements

**Scope and reproducibility.** Paths below are relative to `podlist-grading/android-41/`. P, T, F mean `phone`, `tablet`, `fold` in that order. A folder plus a number denotes the matching PNG stem including its suffix, with the XML or JSON of that stem. I opened all **932** inventory PNGs in contact sheets, using enlargements, native-pixel crops and direct samples for detail. I did not inspect every image at 1:1. No screen was graded from a tree alone. Exact focus, checked properties, accessible names and bounds sometimes rely on the tree alone. Timers can differ between sequential PNG and dump. Logs establish inputs, process and window state.

| Inventory rows opened | P | T | F |
|---|---:|---:|---:|
| `sim/<target>/setup/01–03`, both `light` and `dark` 00, 10–20, 30–38, 40–44, 50–51 | 59 | 59 | 59 |
| `<target>/{setup,light,player,dark,large,behaviour,editing,probes,lifecycle,feedback}`, all numbered and lettered frames | 181 | 177 | 191 |
| `supplement/<target>/18–20`, `fallback/<target>/1-mini` through final return | 26 | 22 | 25 |
| `settings/<target>/01–07`, `audio/<target>/01–08`, `trim/<target>/01–06`, `reveal/<target>/01–20` including substeps | 44 | 45 | 44 |
| **Total** | **310** | **303** | **319** |

I used `inventory.tsv` for the full filename list and `comparison.tsv` for the paired rectangles. I compared setup 03, light 11/15/16/32/41/50 and dark 12/15/36/41/50 with their **mapped** emulator counterparts, including queue, player, sheet and selection content. Across 31 anchors per target the largest edge differences were 0.381 / 0 / 0.410 dp. No missing anchor, breach of 2 dp or other material mismatch. In-app appearance Undo, clock, position and simulated chrome account for visible differences. All 177 visual frames stand. I excluded simulated bars from edge judgments and used complete emulator sequences for transitions. The separately named no-cover `fallback` experiment is independent of the comparison rule.

The following tables are my measurement record. Scripts are under `input/` including `matrix.py`, `extras.py`, `probes.py`, `lifecycle.py` and `feedback.py`, with `toolbar.py`, `fallback.py`, `settings.py`, `audio.py`, `trim.py` and `reveal.py` in the evidence root. I cross-checked the respective run-info, per-run logs, captures and raw tests. All coordinates use original pixels from top left. Stability tolerance is **2 px** within one runtime and layout. No timed hardware runs, frame-by-frame recording or controlled delayed typing run were supplied.

| Profile | Flat geometry and working scale | Transition evidence |
|---|---|---|
| Pixel 7 | 1080×2400, 420 dpi, 411×914 dp, top inset about 136 px | `behaviour/02–04` rotation 0 → 1 at 2400×1080 → 0. Pause remains available at 0:24 → 0:30 → 0:36. Short landscape goes to one pane with side navigation. |
| Pixel Tablet | 2560×1600, 320 dpi, 1280×800 dp, top inset 48 px | Same steps at 0:24 → 0:31 → 0:37. Rotation 1 at 1600×2560 keeps the rail with one pane, then the split returns. `probes/11–12` actually places Default in a 776×1380 window at (892,102)–(1668,1482), 388×690 dp, then full screen. Caption and app controls remain separate. |
| Pixel 9 Pro Fold | 2076×2152, 390 dpi, 852×883 dp, top inset about 136 px. Closed 1080×2424, 443×994 dp | `behaviour/02,03-0-book,03-1-tabletop,03-2-closed,03-3-flat` goes open → half portrait → half landscape 2152×2076 → closed portrait → open (states 2/1/1/0/2). Pause and 0:24 → 0:35 → 0:59 → 1:11 → 1:28 persist. Book art ends x999 and seek starts x1093 around x1038. Tabletop art ends y999 and seek begins y1212 around y1038. Final rotation and content settle despite the intermediate rotation warning. |

### Browse, play and return

| Strip | Result and stability evidence |
|---|---|
| `setup/01–03`, `sim/*/{light,dark}/00-start` | Local and server paths are explicit. The server form gives an HTTPS example and private-network advice. Populated Views has three shortcuts and Latest Episodes. First light New this week rectangles are (42,346)–(329,398), (192,207)–(411,247), (234,331)–(498,379). |
| F1 `light/10–23`, `dark,large/10–15` | Default opens with Market Hours 2/4, then Deep Field 1/4 shows Pause in 12 and Play in 12b. Expanded 13 is paused. Sleep 15 offers immediate presets, end and custom minutes. Back, Entries, return and collapse work. 20/20b opens and closes Entry commands. History offers Show Entries, Timeline and Entries return in 21–23. Dark and enlarged cover actions and transport. The mini transport top left stays (512,1967) / (1340,1414) / (1110,1926) through light 12→12b and dark 14→15. At 200% it stays (538,1925) / (1400,1414) / (1184,1926) through 14→15. Each of the nine before/after comparisons has zero displacement on both axes. |
| F2 `light/30–38`, `dark,large/20–28`, `sim/*/{light,dark}/33-add-from-detail,36-add` | Library → Deep Field, five Episodes → The quiet edge of the solar system. Both Add routes show the same selected Default, move explanation preserving progress, Commute, Workshop, New Playlist, Play next and Play last. Dismissal returns to the originating context. Phone dark 21 arrives without IME, 21a opens it by deliberate tap, 21b dismisses it per matrix.log. |
| F3 `light/40–44`, `dark,large/30–32`, `sim/*/{light,dark}/40–44,50–51` | Under 30 minutes shows six, shortest first. Add 42 and return work in light. The dark simulator shows that layout too. Dark and large emulator scripts return after opening the View without trying that sheet. Settings and Back restore the directory. |
| F4 `player, dark, large/01–07` | Paused expand → Sleep → return → Entries → 05a Switch and play → 05b dismissed → player → mini. Commute 3 and Workshop 2 remain separate. At 200%, first count bottom to Workshop top is 1022→1064 / 588→620 / 796→836. The menu does not switch on dismiss. |
| `behaviour/06–11*` | Deep Field persists through the same rotation and fold series as playback. In book, list ends x1038, detail on the right. In tabletop, Select Subscriptions ends y1029 and the detail toolbar starts y1048. Tab 09→10 reaches Back then Subscription settings on P, Views then Playlists on T/F. T/F 11-hover shows hover emphasis, no readable tooltip in that 550 ms PNG or later dump. 11-right opens Play now, Add and Select Episode at the row. Tooltip duration and physical pointer shape remain open. |

### Edit, recover and navigate

| Strip | Result and measurements |
|---|---|
| `editing/00–07` | Protocol 11 retains Volume boost, explains the required server update and disables the newer effects individually. **All three reached Listening stats** at 03. Under 1 minute on P/T, 1 minute on F, zero finished, one-day streak and a chart. 04 returns to Settings, 05 Views, 06 selected New View name, 07 back. |
| F5 `editing/10–15` | Library search starts focused with 15 Episodes. “quiet” narrows to one, IME clears, detail opens and Back retains the query without refocusing or summoning the keyboard. Next Back returns to Views. IME tops 1517 / 864 / 1372. Field origins through typing are (42,346) / (1236,208) / (1093,331). |
| F6 `editing/20–26` | Weekend keeps focus through rotation or the cover and return, then reopen. Name goes from the same origins as F5 to (178,85) / (320,208) / (39,347) and back exactly. Create moves beside the field on short P. `extra.log` still shows PIDs 5195 / 5394 / 5175 after the kill request. This demonstrates resume only. |
| F7 `probes/01–05*` | F also visits half-open 01b then flat 01c. Long press selects one, Ctrl+A checks five, Back exits selection. First title y972→928 / 684→629 / 911→911 on scroll 04→05. Flat F already fits. F 05a→05b genuinely scrolls the lower pane. Counting galaxies goes y1405→1249, Why the night sky is dark appears at y1729, upper Library stays put. Last Play icon is legible, but its exposed node is only 96 px high at the mini player boundary. This frame need not be the end of travel. |
| F8 `probes/06–16` where present | Entries → History → Listening Timeline → Entries. T window change above retains Default. F 11, 11a, 11b and 12 retain the current Playlist through cover, dark, enlarged and open. Cover 13 Views, 14–16 Search already contains “quiet”, then still “quiet” and one result. No doubled query or evidence of a fresh blank search in this sequence. |
| Local `probes/20–24` | Guide appears at both scales. Hide leaves No Subscriptions yet and Add podcasts, with the empty preview beside the wide directory. P 20a1/20a2 opens Add with keyboard and returns to enlarged guide. 20c is still hidden at 200%. 20e/20f/20g opens Add, closes IME while retaining Add, then returns to Views. All reach empty Library, Add, still Add after first Back, then local Playlists. |
| F9 `lifecycle/02–03` | Outdoors restored on New Playlist, unfocused with keyboard closed. `lifecycle.log` shows 12257→absent→12476 / 12569→absent→12831 / 14419→absent→14631. These are actual process replacements. Exact caret and arbitrary scrolled context after death remain unverified. |
| F10 `feedback/00–03` | Default yields the inline red duplicate error and disabled Create Playlist. Outdoors clears it. Enter creates, opens Entries, focuses that tab and offers Undo. Name rectangles stay (42,346)–(1038,587) / (1236,208)–(2356,390) / (1093,331)–(2037,554) through validation and correction. No input shift. |
| `feedback/04,04b,04c,05` | Ctrl+Z moves Outdoors to Trash. Focus goes to New Playlist. Wide detail says Preview of “Default”, not a selected Outdoors. At 04 only snackbar Redo offers that reversal. At 04b P/F still have it, T already has toolbar Redo. At 04c all have toolbar `Redo: Restore Playlist “Outdoors”` and no snackbar. New Playlist stays at (817,157) / (784,64) / (751,155). Ctrl+Shift+Z restores and focuses Entries with Undo. |
| `feedback/06–14,16–17`, `supplement/*/18–20` | Entries keeps focus through contrast changes. 09 History, 10 Listening Timeline, 11 Shift+Tab History, 11a Find Episodes. Dark 12-tab Timeline then 12-next Find Episodes. Large 13-tab History then 13-next Timeline. The Entries selection underline is independent of focus. 14 again offers Redo in the snackbar, so the conditional toolbar tap was skipped. 16 Help area, 17 five shortcuts and editing exception. At 18 P shows directory and T/F still show Settings alongside the directory. Toolbar Redo is present, 19 restores Outdoors with Undo, 20 settles to toolbar Undo. Touch clears keyboard focus. |

No observed FLOW-01/02/04 violation in these pairs. System changes, requested pane changes, scrolling and deliberate focus transfers are accounted for. Intermediate frames, late completions during renewed typing and audio continuity between stills are separate questions.


### Covers, offline feedback and actual Settings outcomes

- **No covers, all targets.** `fallback/*/{1,2}-{mini,expanded}` shows blue DF with stepped corners at 1/4, rust MH with stripes at 2/4. The identities stay distinct across player sizes even with no downloaded cover. Show-level art remains the same for two different Market Hours Episodes in 2-expanded and 12-switched. The latter changes Playlist, date and fraction. Both expanded durations read 37:20 despite different feed lengths. The single silent media file makes this a poor test of duration accuracy or sound.
- **Recovery.** `fallback/*/2a-before,2b-error,2c-recovered` and each `no-cover-server.log` show one failed pull on port 8766 (HTTP 503, since 26), “The server couldn’t sync. Showing local data.” and Try again above the player, then a clear screen with local queue and position intact. No evidence of pressing Try again or testing production reliability.
- **Commands.** `fallback/*/3–6` Ctrl+P gives Pause at 12:43 then Play at 12:45. Ctrl+F focuses an empty field with 15 results, R alone gives “r” and 12, Delete restores 15 and the keyboard is dismissed. 7–10 Play next adds Who sets the price of rice? in slot **3**, leaving the shipping container current at 2/5. 11–13 Switch and play opens Commute, rice 1/3, Pause, 22:04→22:08. IME false at Entries and after switching on all profiles. F 14–16 shows Search on collapse, Commute on reopening, then its three Entries without IME. P 14–15 on a separate hidden-guide local profile confirms 200% direct Add with IME, first Back still Add without IME, second Back Views.
- **Standalone pass.** `settings/*/01,02a–c-before/after,03–07` and settings.log. Volume boost, Normalize volume, Mono audio each go unchecked→checked with a named On confirmation and Undo. The intervening resets are separate inputs. Stats 04 is the empty local result with Find something to play. 05 returns, 06 dark and 07 enlarged show Settings. `audio/*/01–08` and audio.log begin scrolled past Trim on P/F. Only T opens the sheet in 02 and backs out with Off unchanged. All reach the Listening stats row 04, empty stats 05 and Settings 06–08 including dark and enlarged. These passes establish neither a server upgrade nor an audible effect.

| Same local profile, each P/T/F, per-folder logs and XML checked | Before → action → result |
|---|---|
| `trim/*/01–06` fresh | Off selected. Sheet title Trim silence, “Shorten long pauses without changing speech speed.” Example maps 2 seconds to 1.5 Gentle, 1.2 Balanced and 0.8 Aggressive. Four options plus Cancel. Choosing Gentle closes and updates the same titled, described row. In 04 P loses the heading, retains 13 px of the value box and the helper at y338. T still shows the whole setting at y359. F loses it completely. 05 Undo shows Off, 06 Redo Gentle with full heading and help at heading y346 / 359 / 331 respectively. T never needed to move. |
| `reveal/*/01–04` farther away | Neither label nor explanation visible at 01 or 03. 02 restores Off, 04 Gentle, full row and explanation at y346 / 208 / 331 both times. Redo follows Undo and vice versa. |
| `reveal/*/05–09` two sequential taps | Normalize / Mono checked pairs **11 → 10 → 00 → 10 → 11**. Only the latest change to Mono is announced visually at 05. The next messages restore Mono Off, Normalize Off, Normalize On, Mono On. The toolbar can simultaneously offer the other direction for a different edit. Normalize and Mono label y pairs stay 600/1108, 405/753, 567/1041 throughout. No evidence of lost edits, simultaneous taps or elapsed time. |
| `reveal/*/10–12` | Resume with context On → Off → On, matching Changed/Restored and Undo/Redo/Undo. Label y1297 / 899 / 1215 fixed. |
| `reveal/*/13–16,17–20` | Right opens with Play selected, then Star → Play → Star at y1189 / 1239 / 1572. Left opens with Star selected, then Play → Star → Play at y1389 / 1147 / 1381. Choosing closes each sheet. Each changed row stays stationary through both reversals. Scroll between the two groups brings Left farther up on T/F. Both finish with the intended values and Undo. |

### Pixel and access checks

I sampled solid glyph interiors and adjacent rendered backgrounds in the original PNGs and used linearized sRGB relative luminance with the 0.05 offset. Ratios below are foreground to actual background. Thresholds are 4.5 for normal text, 3 for large text and necessary graphics. Antialiasing fringes, disabled states and decoration are excluded.

| Region | Light | Dark or changed state |
|---|---|---|
| `sim/*/{light,dark}/00-start` New this week and first Play glyph | #1b1b21 over #faf8ff **16.27** | #e4e1e9 over #121318 **14.35** |
| First Market Hours metadata, same surfaces | #46464f **8.86** | #c7c5d0 **10.89** |
| `sim/*/{light,dark}/15-expanded` seek track, then thumb | #777680 on #f4f3fc **4.07**, thumb **6.18** | #918f9a on #1a1b23 **5.39**, thumb **10.10** |
| P expanded Play | white on #2b50c8 **6.81** | #002781 on #b8c4ff **7.70** |
| `probes/02` selected progress line and `reveal/*/05` notice | #666672 over #dfe1f9 **4.39** for the graphic | Message #f2f0fa and Undo #b8c4ff over #303038 **11.60 / 7.71** |
| `feedback/06→07→08` Entries focus stroke and inside fill | #2b50c8 over #e5e7f9 **5.55** | #002781 over #e1e3f2 **10.25**, then back to **5.55** |
| `feedback/11a,12-dark-tab,12-dark-next`, also focus-measurements.log | Find Episodes outline **10.87** | Timeline **8.98**, Find Episodes **5.61** |

I verified the change at (160,538), (1326,354), (1202,508) against fill 13 px lower in each frame. This establishes a real response to system contrast for those controls. Zero measured text or essential graphic contrast misses. No exhaustive claim for every theme combination, unknown artwork or moving background.

**Size.** MainActivity.kt uses a restrained scale including 12/18 sp annotations, 14/21 support, 16/24 body, 17/24 title and 20/28. Light 00 Play now starts at (912,1028) / (2260,205) / (1920,354) with 126 / 96 / 117 px sides, exactly 48 dp. Mini player about 72 dp. Expanded Position reports 116 / 88 / 107 px of height, about 44 dp. `PlayerPresentation.kt` sets a 48 dp minimum on the Material slider. The exported semantics rectangle does not establish its effective hit area. Check by tapping the edges. Likewise, a clipped last Play at the fold scroll boundary does not establish a permanently undersized button.

**Names and states.** I screened all paired trees, including sheets and Settings. I looked for app clickable, long-clickable, checkable, EditText and SeekBar nodes with no text, description, descendant label or hint, then checked empty hits against clipping. Repetitions are node occurrences across frames. APKsim's more limited clickable/input scan found zero blank names among 1,257 / 1,727 / 1,690 occurrences. Android XML gives the following stronger evidence.

| Target | Inspected | Blank fragments | Confirmed fully exposed unnamed actions | Examples |
|---|---:|---:|---:|---|
| P | 3,608 | 7 | 0 | `settings/phone/01,02a–b`, `trim/phone/01,03`. Enabled checkable strip y2109–2127 above navigation, 18 px of the next row. |
| T | 5,038 | 20 | 0 | Three 6 px edges in large 21/25/27, three fallback result edges including 5a with only 18 px above IME, fourteen edge fragments in settings/audio/trim/reveal. |
| F | 5,369 | 17 | 0 | Search editing 10 and fallback 5 expose 31 px above IME, twelve bottom remnants in trim and reveal, three 11 px top fragments in reveal 14–16. |

These are real blank exported fragments. Whether traversal actually stops on them, skips them or scrolls their names into view is unknown. I found no equivalent blank complete command. Current Episode artwork has full podcast, Episode and Entry n of N descriptions, and the queue control names the Playlist and remaining count. Play/Pause, Add, skip durations and Entry actions are independent. Position is a SeekBar, search and Name are editable, checked options and switches change state, and focused tabs can differ from the selected tab. XML alone cannot validate spoken grouping, announcement timing or every range value.

### Implementation and test limits

Source references use only `frozen/apps/android/app/src/` and `frozen/docs/design/android.md`. Kotlin filenames below are in `main/kotlin/app/podlist/` unless identified as tests.

- Each profile's `tests.txt` says **OK (9 tests)**, eight UiStabilityTest and one SheetFeedbackTest. The instrumented assertions cover independent merged and platform actions at 1× and 2×, names and roles on clickable player buttons, the clipped compact condition value, enlarged Add context and both placements, invalid Sleep minutes and first-progress bounds at three widths. The sheet test exercises queued feedback and Undo clear of the Appearance choice and Done at default light. This does not certify all sheets or all overlays.
- `checks/` has 674 tests in 64 XML suites, zero failures, errors or skips, including 92 AdaptiveLayoutTest cases. I used assertions in `test/kotlin/app/podlist/AdaptiveLayoutTest.kt` for specific credit. They check rail thresholds, tabletop action heights 48–60 dp, upper and lower pane boundaries, short editor actions, selected and partly scrolled rows on window changes, synthetic noncentral folds, and visibility of the final control after tabletop scroll. Lines 1675 onward exercise stable visible settings versus reveal when clipped. Lines 1760–1812 check queue/art opposite transport and bounded tablet controls. These are simulated arrangements, separate from the emulator runs.
- `PodListScreens.kt:159–186` keeps the directory mounted and reads route data on IO, comparing before publishing. Stable keys and episode-local progress reduce unrelated work. `BrowsingState.kt` saves keyed offsets and avoids replaying an older database anchor over live restoration. `SearchScreen.kt:29–49` invalidates old actions on query change, retains same-query rows for refresh, debounces changed input 150 ms and defers the pending indicator 350 ms. AdaptiveLayoutTest:1518 controls completion order and verifies obsolete results stay gone. Repeated revision changes can restart evaluation. A slow refresh might leave stale same-query results visible longer. No measured typing lag or stale tap here.
- `FormDraftState.kt:26–44` compares submitted snapshots and per-key versions. `PlaylistSettingsScreen.kt:78–104` reserves feedback space, gates edits while busy and flushes drafts. The successful callback still calls created even if clearing a changed draft returns false. Test leaving and re-entering while a delayed submission completes before treating that navigation risk as a failure. `AppModel.kt` serializes reversible edits with a lock and does database work on IO. The measured two-step history supports that design. Neither the lock nor the tests establish latency.


## Cross-screen inventory

One row covers siblings sharing a pattern on P/T/F. “Bar” means an inverse snackbar centered low, above the player or navigation where present, light text and tinted action in light mode, reversed in dark. “Primary” means PodList blue or its light-on-dark counterpart. Ordinary explanatory text uses neutral secondary ink. “None” means absent in the observed state.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome and server | First Views replaces form | None | None | None | None | None | Centered filled Start on this device, outlined Connect, then trailing Check and connect | Neutral network advice above, HTTPS example under field |
| Views and Library | Count and results below heading | None | None | None | Inline No Subscriptions yet, Add podcasts | None | Top Add or Edit, trailing Play now and Add icons | Numbered Getting started above lists or opposite, blue Hide |
| Add podcasts and Library Search | Inline result count below field | None | None | Bar after insertion | Input prompt under field | None | Find podcasts inside field, trailing row actions | Name or feed example below, Save as a View below query |
| Podcast and Episode | Checked subscription, progress line | None | None | None | None | None | Row Play at end, detail filled Resume under heading | Blue Show podcast details, Show notes below actions |
| Add sheet | Bar “Added 1 Entry to …” | None | Playlist radio choices under Episode | Bar Undo | None | None | Bottom trailing Play last beside Play next | Neutral move and progress explanation under Default |
| Playlist, Entries and History | New row, current bar and text | Bar sync failure with Try again | Switch and play menu at trigger | Bar, then named top history action | Inline No History yet, Show Entries or no Entries, Find Episodes | None | Play from here trailing, Switch Playlist in header | Counts and Clear on Played by title |
| Mini, expanded and Sleep | Play/Pause glyph, position and fraction | None | Sleep presets and Minutes field | None | None | None | Central primary transport, Start timer bottom trailing | Numeric skips, Episode date and duration, number next |
| New Playlist and New View | Bar Created/Restored on destination, View match count inline | Red duplicate below Name | None | Bar Undo/Redo then toolbar | None | Disabled Create for duplicate | Trailing filled Create above IME, inline on short window | Draft guidance above View conditions |
| Settings, effects and swipes | Bar Changed/Restored setting to value, checked row | None | Bottom choice sheet, selected option and Cancel | Bar, then toolbar on current page or directory | None | Update advice and disabled rows in place, other actions live | Whole row or end switch, tap choice to apply | Effect summary under row, numeric example in Trim sheet |
| Stats and Help | Period values and chart | None | None | Prior edit in toolbar when available | Inline No listening yet, Find something to play | None | Info beside heading, Done bottom trailing on shortcuts | Day interaction text, keys paired with commands |

**Mismatches and intentional distinctions.** The Changed/Restored messages in reveal 05 and 14–16 sit across the whole window even for a right-pane edit. The history action later sits in the other pane. The cause, confirmation and persistent recovery are farther apart than on phone. The bar masks adjacent content in these pairs and in P settings 02b-after. I count this against light polish and stability, with no demonstrated loss of the requested follow-up. Playlist creation and setting changes use the same past-tense convention. “Moved … to Trash” and “Restored …” give the outcome, while the action gives the next direction. I found no conflicting status colors. Red by Name and an inverse sync warning distinguish local validation from a recoverable service condition. The Settings design text at lines 121 and 123 disagrees on keeping the swipe picker open. `SettingsScreen.kt:172–182`, reveal 13→14 and 17→18 agree on immediate close. I used the observed behavior and the later single-choice rule. This is a documentation inconsistency. I found no competing main-action placements among like editors at the same width.

## Checklist

Verdicts apply to all three unless split below. A pass is bounded by the samples or explicit implementation stated. C designates frozen source or a specific assertion. S means image, R means the named emulator run including its logs and platform tree. All Mac and web additions are N/A by target.

| Pass on P, T and F | Basis |
|---|---|
| FLOW-01, FLOW-02, FLOW-04, FLOW-05, FLOW-06, FLOW-07 | F1 transport and F10 Name/toolbar coordinates, F5 caret ownership, error and recovery visibility, matched tops of the three Stats periods on P and of wide peers on T/F, empty state and commit positions. FLOW-05 applies to visible peers even on P. |
| KEY-04, KEY-08 | F5, F6, F10 forward/reverse traversal and ring samples, feedback 17 plus MainActivity system shortcut group. |
| DLG-01, DLG-02, DLG-03, DLG-07, DLG-09 | No confirmation for reversible changes. C IncomingContent.kt:40–46 gives “Show download progress?”, a reason, Continue and Not now. Observed choice sheets offer Cancel, shortcut sheet Done, switch and context menus anchor to their triggers. |
| CTRL-03, CTRL-04, CTRL-06, CTRL-07 | Persistent Name, Minutes, address and scoped Search labels. Duplicate field and minutes validation, numeric formatting and constrained tablet width. Related Entry commands in light 20 with Play outside. |
| LIST-02, LIST-03, LIST-06 | Contextual list headings, View sort in ViewEditor.kt with order in Under 30 minutes, selected radio, tab and current row markers. |
| DATA-01, DATA-04, DATA-05 | F6 and confirmed F9 restore, F10 and reveal 01–20 reverse multiple steps, bring clipped rows back and leave visible rows still. |
| DRAG-01, DRAG-03 | C EntryDragging.kt implements handle movement and custom actions, light 20 offers Move up/down. AppModel.kt:286 onward builds inverse move inside transaction. OPML selection has picker and confirmation before import. Actual pointer drop quality is unverified. |
| APPEAR-04, APPEAR-09, APPEAR-10 | Measured pairs above, aligned skip/play and destination icons, filled transport and focus outlines stay distinct. Static delineation assessed, animation quality open. |
| TYPE-02, TYPE-03, TYPE-05, TYPE-07, TYPE-08 | Type scale and 200% comparisons including long wrapping Episode names and F4 menu. Sentence case, short initials, curly punctuation and typographic time minus. |
| COPY-01, COPY-02, COPY-03, COPY-04 | Consistent nouns and action verbs, duplicate explanation adjoining Name, sync recovery, empty History, Library and Stats actions. |
| AX-01, AX-02, AX-05 | Named complete controls and states in the tree scan and instrumented tests, current text with side marker, checkbox and tab cues, visible position, timer and pause. Blank edge fragments and live speech limits above. |
| START-02, START-03, START-04, START-05, START-06 | Guide Hide and return, later Settings help, device-only entry. AndroidDownloads.kt:125 and IncomingContent.kt tie notification explanation to download and say “Allow notifications to see download progress and stop a download.” System prompt execution untested. |
| EDIT-05 | C PodcastPageScreen.kt:544 copies feed address and Sharing.kt exports useful plain URL/title. No rich document editor. |
| WIN-03, TOOL-06, SET-01 | Rotated editor, large layouts, T freeform and F postures. Collapsed player reopens and hidden guide is available in Help. Global settings, subscription settings and player Sleep have distinct scopes. |

| Other verdicts | IDs and limits |
|---|---|
| Pass T and F only | SIDE-04. Selected Deep Field and Under 30 minutes remain marked opposite their details. A labeled Preview at the directory root does not imply a selection. |
| N/A P only | SIDE-04. No simultaneous source and selected detail. |
| N/A all | LIST-01, LIST-04 for the observed single-column feeds and period cards with no tabular browser, COPY-05 no generated content, START-07 no account creation, SIDE-03 no user-hidden sidebar. |
| N/O all, flows and keyboard | FLOW-03, KEY-01, KEY-06, KEY-07. No controlled late save while typing, exhaustive keyboard walk, layout switch or page-key run. |
| N/O all, controls and lists | DLG-04, DLG-05, CTRL-02, CTRL-05, CTRL-08, LIST-05, LIST-07. Destructive defaults and Escape, mixed hierarchy, pressed transition, long transfer, disclosure restoration and arrow traversal untested. |
| N/O all, state and pointer | DATA-06, DRAG-05, DRAG-06, PTR-03, PTR-04. Keyed restoration and drag cues in code are promising. No complete scrolled relaunch or drag run. T/F secondary click and hover establish only part of pointer behavior. |
| N/O all, appearance and access | APPEAR-03, APPEAR-05, APPEAR-11, TYPE-06, AX-04. Incomplete combinations of contrast and transparency, motion, intermediate loading frames, three typical full prose lines and actual assistive input. |
| N/O all, launch and performance | START-01, EDIT-02, RESP-01, RESP-02, FOOT-02. No launch timing, full clipboard/key matrix, hardware response percentiles, typing or scroll trace. |


| Target | Pass | Fail | N/O | N/A | Coverage of applicable checks |
|---|---:|---:|---:|---:|---:|
| Phone | 49 | 0 | 26 | 6 | **49/75 = 65.3%** |
| Tablet | 50 | 0 | 26 | 5 | **50/76 = 65.8%** |
| Foldable | 50 | 0 | 26 | 5 | **50/76 = 65.8%** |

Each row totals 81. No verified blocker, major or minor checklist failure. This is narrower than a claim of conformance. For example, the aligned first period labels in editing 03 share y473 / 304 / 448 exactly, whereas the absence of a live drag gives no evidence of pointer tracking. The exposed neighboring rows and uncertainty at scroll edges still matter for polish and access.

### Android platform signals

N means Native, A Adapted. A dash denotes a signal outside that target. R refers only to the specific API 36 emulator profiles above. C supports interpretation without substituting for actual input.

| Signal | P | T | F | Evidence and boundaries |
|---|---|---|---|---|
| L1 Navigation | N | N | N | S/R light 00, 11, 31, 41. Three labeled peers with actions separate, Up inside, bar on P and cover, rail on larger windows. |
| L2 Visual language | A | A | A | S sim 11, 15, 16, 33. Material menus, fields and choices, custom blue transport, fraction badge, thin progress and marked current row. |
| L3 Density, type and edges | A | A | A | S/R 48 dp primary samples, system edge clearance, 200% wrapping, short landscape editor and IME. Slider and last visible row caveats above. |
| B1 System navigation | N | N | N | R F2–F5, selection Back and Add keyboard dismissal. C PlayerPresentation.kt:210 handles predictive Back for expanded playback. Gesture preview and cancellation N/O. |
| B2 Preferences and access | A | A | A | R theme changes, 200% F4, F10 contrast pixels, checked states, names and focus. C System default, Light and Dark. Non-English language changes and live TalkBack N/O. |
| B3 System surfaces and lifecycle | N | N | N | R F9 actual new processes. C Sharing.kt uses ACTION_SEND and createChooser, AndroidDownloads.kt creates a low-importance downloads channel, IncomingContent.kt requests contextual access. Chooser destinations, notification delivery and external controls N/O. |
| L4 Uses window | — | N | A | S/R T bounded 560 dp Name field, list/detail, paired art and transport. F uses two panes on flat inner window, rail and bounded sheets, compresses titles at 200%. |
| B4 Input parity | — | A | A | R 09–11 behavior, F7, F10 and fallback demonstrate focus, shortcuts, hover and row secondary click. Keyboard attachment, hover text persistence, stylus and live drag N/O. No zoomable work surface in these tasks. |
| B5 Windowing and transfer | — | N | A | R T probes 11–12 freeform and return, F book, tabletop and cover resize without lost detail. C entry reorder and OPML picker/drop path. External transfer, arbitrary F desktop windows and simultaneous apps N/O. |
| B6 Connected displays | — | N/O | N/O | No move to another connected display. Cover transition is a separate test. |
| L5 Fold-aware layout | — | — | N | S/R F behaviour 03 and 07 series. Separating axis respected in both orientations. 05a/05b scroll lower content independently. |
| B7 Fold continuity | — | — | A | R F playback position advances, podcast persists and Weekend returns focused. C tests keyed partial scroll and selected Episode. Exact live scroll offset through every fold and physical hinge behavior N/O. |
| B8 Cover and inner displays | — | — | N | R F probes 11–16, editing 24–25. Cover gets a phone stack at actual width in light, dark and 200%, inner regains directory and rail. |

## Scores

All scores use the 0–10 rubric. **7.0–8.9 is Strong**, above merely conventional execution and below a reference example. **9.0–10 is Exemplary**. One category number covers the observed appearances unless separated. Stability is in order **light / dark / 200% light / increased contrast**. The last is limited to the F10 focus sequence. Behavioral judgments are partial in scope, supported by recorded running-app input. No blocker or major cap applies in any category. Each lowest stability band limits Consistency & polish to 8.9. No credit or penalty for N/O checks.

### Android phone · Pixel 7

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.5 | Strong. Title and secondary lines separate time, source and state even in dense light 41. Large 31 keeps words intact but fits only two full result titles. | Legibility, hierarchy |
| Hierarchy | 8.3 | Strong. Resume dominates Episode 32 and Sleep clearly splits immediate and custom actions. Entries and the mini queue icon require more interpretation. | Primary action, recognition |
| Spacing & density | 8.2 | Strong. 48 dp Add and Play share a compact row without clipping the normal title. At 200% the player and navigation leave only two complete Entries in 05. | Target size, scan rhythm |
| Color & contrast | 8.8 | Strong. Metadata 8.86/10.89, high-contrast focus actually darkens, blue Play remains distinct. Thin progress requires attention. | Contrast, redundant cues |
| Iconography | 8.1 | Strong. Skip intervals read instantly. The small stacked-list and list-plus marks in light 00 and 11 carry closely related but different commands. | Familiarity, discoverability |
| Consistency & polish | 8.5 (stability 8.6 / 8.8 / 8.6 / 8.8) | Strong. Fixed mini controls, Name and toolbar through F1 and F10. Neighboring settings get covered at 02b-after. Dark 21 and enlarged Add preserve intentional focus. | Stability, feedback |
| Clarity | 7.8 | Strong. Local setup, duplicate and sync copy lead to action. The mini player cannot distinguish two same-show Episodes without queue knowledge. The spoken label can. | Recognition, plain language |
| Platform fit | **8.8** | Strong. Looks 8.8, Behaves 8.8, (8.8 + 17.6) / 3. Three destinations, IME-first Back, labeled controls and real process restoration. | Android conventions |
| Interaction & feedback | 8.7 | Strong. Ctrl+F immediately takes input, Play next preserves the cursor, Undo restores offscreen values. Feedback can hide the next row. | Reversibility, direct manipulation |
| **Overall** | **8.4** | Finding, queuing and resuming work naturally one-handed. Identifying a paused Episode by sight limits confidence most. Lowest Clarity 7.8 gives a ceiling of 9.8. | Task success and platform fit |

### Android tablet · Pixel Tablet

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.6 | Strong. In large 31 the first two titles remain one line each, while the longer second Entry in large 10 can wrap. Subdued metadata holds up in dark. | Legibility, semantic scale |
| Hierarchy | 8.2 | Strong. The marked podcast anchors detail in 31, and Preview distinguishes context after deletion. A distant directory history icon is less clearly related to an edit. | Proximity, selection |
| Spacing & density | 7.9 | Strong. Width caps make forms readable and the player pairs art with transport. The Name field occupies 1120 of 2560 px, and the three-row directory leaves substantial unused space alongside long detail. | Use available space, comfortable measure |
| Color & contrast | 8.8 | Strong. F10 focus 5.55→10.25 and the selected bar differentiate selection from keyboard location. Quiet panel boundaries depend on alignment. | Contrast, grouping |
| Iconography | 8.3 | Strong. Rail labels, visible toolbar commands and numeric transport work at distance. The history arrow alone gives little clue to its scope. | Recognition, command visibility |
| Consistency & polish | 8.3 (stability 8.3 / 8.7 / 8.6 / 8.8) | Strong. Stable 04→04c toolbar and reveal 05–12 row positions. The center bar crosses pane boundaries and obscures neighbors in reveal 05 and 14. | Stability, proximity |
| Clarity | 8.1 | Strong. Switch and play states consequences. Settings explains disabled effects. The lasting reversal lives far from its subject, and the artwork identity tradeoff remains. | Feedback near cause |
| Platform fit | **8.9** | Strong. Looks 8.9, Behaves 8.9, (8.9 + 17.8) / 3. Freeform, rail, right-click and portrait adaptation preserve work. | Window adaptation, input parity |
| Interaction & feedback | 8.6 | Strong. Multi-step recovery, menu anchoring and scrolled Settings restoration are convincing. Locating the next available reversal takes a cross-pane scan. | Control, reversibility |
| **Overall** | **8.5** | A capable two-pane listening workspace, particularly through resize. The allocation of space and distance between setting and feedback hold it back. Lowest Spacing 7.9 gives a ceiling of 9.9. | Task success and platform fit |

### Android foldable · Pixel 9 Pro Fold

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.3 | Strong. Enlarged titles remain whole on cover and inner. In large 10 the first two inner titles each take 183 px of height, making names and metadata harder to scan together. | Legibility, hierarchy |
| Hierarchy | 8.4 | Strong. Artwork and transport divide clearly at the hinge. Selected detail stays obvious in book. At large scale both directory and detail demand similar attention. | Focus, spatial continuity |
| Spacing & density | 7.8 | Strong. Fold clearance and independent lower scrolling work. In large 31 the first two titles begin 522 px apart. A persistent directory constrains the working pane. | Adaptive density, target size |
| Color & contrast | 8.7 | Strong. Selected row has bar and fill, dark cover 11a keeps the player distinct, contrast mode strengthens the focus ring. Small marks still carry much of the state. | Contrast, noncolor cues |
| Iconography | 8.2 | Strong. Rail becomes labeled bar on cover. Search becomes a compact toolbar action in tabletop. The queue icon and fallback initials still rely on context. | Familiarity, continuity |
| Consistency & polish | 8.4 (stability 8.5 / 8.7 / 8.4 / 8.8) | Strong. F6 origin returns exactly and playback survives four changes. Lower-pane cutoff in 05b and compressed large 10 reduce visual calm. Dark and contrast observations cover fewer transitions. | Stability, craft |
| Clarity | 8.0 | Strong. Default and Entry fraction survive folding. Large type exposes the cost of repeated source metadata, and same-show art gives limited identity on cover. | Recognition, economy |
| Platform fit | **9.0** | Exemplary observed adaptation. Looks 9.2, Behaves 8.9, (9.2 + 17.8) / 3. Real emulator book, tabletop and cover layouts preserve both media and editing. External displays remain N/O. | Posture-aware Android behavior |
| Interaction & feedback | 8.7 | Strong. Lower-pane scroll, cover Search, restored draft, keyboard navigation and Undo all work. Check edge targets and live traversal before calling the interactions exemplary. | Continuity, recoverability |
| **Overall** | **8.5** | The task survives the physical configuration changes represented by the emulator. Enlarged inner-pane density is the principal limit. Lowest Spacing 7.8 gives a ceiling of 9.8. | Task success and platform fit |


## Next step · ranked findings

No confirmed data loss, inaccessible whole command or blocked main task emerged. I would start with **phone player identity**, the lowest-scoring clarity issue on the most constrained everyday surface. The first three are design opportunities ranked by effect on the task. The fourth is a visible polish defect. The last two are verification risks with conditional fixes. No named anti-pattern fully describes these observations. In particular the persistent toolbar recovery avoids “Toast-and-vanish”.

1. **Moderate · P first, also T/F and cover · recognize the paused Episode.** Compare `fallback/phone/2-mini`, `2-expanded` and `12-switched`, with the same stems on T/F. The two Market Hours Episodes share initials and pattern. A fraction such as 2/4 is a location that can change to 2/5 as in 8-inserted. It is a weak identifier after a queue edit. The expanded player already gives Nov 3 versus Nov 6, the mini has no equivalent. `PlayerPresentation.kt:227–249` keys the fallback to the show and allows up to 70 dp for the fraction. **Recognition and AX-02.** Try a compact published date below the fraction when both fit, keeping the existing accessible identity and the 48 dp targets. At larger type retain the fraction alone if necessary. Side by side, a listener should distinguish these two dates before opening the player, with no names, extra focus stop or moving Play button. Same-day shows still need the Episode action.
2. **Moderate · F · give enlarged detail more usable width.** `fold/large/10-f1-01-playlists` gives the first title x1233–1900, 667 px or 274 dp, across two lines. The same title in `fold/large/05-f4-05-up-next` takes one line in the wider queue. In `fold/large/31-f3-02-view` the first two titles start at y641 and 1163. `AdaptiveFrame.kt:217–226` already reduces the directory from 328 to 288 dp at large scale. The remaining issue is sharing a narrow window with a rail and a second permanent column. **Spacing and TYPE-05.** Compare a flat-only single detail when measured title space falls below a useful width at 200%. Retain source selection and offset on Back. Keep book and tabletop partitioning. A win shows more complete results, fewer wrapped title lines and unchanged target sizes without losing one's place. The cost is losing simultaneous context, so first test this in focused detail only.
3. **Moderate · T · use spare space for recovery.** `tablet/feedback/01-duplicate` has a bounded field at x1236–2356. In 03 the confirmation starts x768 and in `tablet/feedback/04c-after-snackbar` the persistent reversal is x688–784. The directory owns history by design, the root owns transient feedback, and the working pane starts much farther right. **Proximity and DATA-05.** Keep the directory history slot. Anchor the transient edit result to the pane it affects when the pane is wide enough, preserving the readable field cap. Compare 03→04c and `reveal/tablet/05–09` side by side. The message and its button should be easy to find from the changed row, with a single action per direction and no row or focus movement.
4. **Minor · all · neighboring values disappear under feedback.** In `reveal/tablet/14-selected` Swipe left reaches y1424 at the bar's top and its value cannot be read. In 05-both, Check feeds' “Every 30 minutes” at y1445–1478 lies behind that bar. Compare `settings/phone/02b-normalize-after` near Enhance speech and `reveal/fold/05-both` where only y1931–1937 of the next value is exposed. The changed setting and Undo are visible throughout, so this is a craft issue below FLOW-04 severity. `PlayerPresentation.kt:206` hosts a window overlay and `SettingsRows.kt:34–50` tests list viewport bounds only. **Stability and legibility.** Allow persistent bottom scroll clearance for one notice and factor actual overlay bounds into any requested reveal. Avoid adding changing padding on every confirmation. Check that a user can scroll the next value clear while the report is visible, and already visible changed rows stay still.
5. **Potentially high if reproducible · all · clipped accessibility fragments.** The 7 / 20 / 17 edge occurrences above include enabled actions. `EditorComponents.kt:48–58,270 onward` supplies explicit compact condition semantics but ordinary rows can depend on descendants clipped from the tree. **AX-01.** First traverse those edges with TalkBack and Switch Access, including T fallback 5a and F reveal 14. If a blank stop is reachable, expose one name, value and state on the actionable parent as for the compact condition, retaining independent child buttons. Verify one announcement before and after scroll. Do not hide partial rows indiscriminately.
6. **Unverified · all, F tabletop especially · hit areas and late work.** Position exports roughly 44 dp and `fold/probes/05b-tabletop-scrolled` Play reports y1730–1826 beside a mini surface starting y1823. **L3, WIN-03 and AX-04.** Check edge taps and the final scroll stop before changing padding. If the last target cannot clear the player, add only the needed end inset. Independently delay search revision and Playlist creation while leaving and reopening the editor. **FLOW-03 and RESP-01/02.** If an old completion steals navigation, gate the successful navigation on the still-current draft and route. No such failure was recorded.

**Limits on the grades.** Live speech and assistive traversal, physical hinge handling, attached or connected displays, end-to-end permission and sharing behavior, hardware latency, timed typing, animation hitches, release footprint and real sound remain unmeasured. The fixture is a fictional library and one silent file. A local replay outage and recovery establish only the displayed local-data path. No other performance binary entered these scores. This audit ends at recommendations.
