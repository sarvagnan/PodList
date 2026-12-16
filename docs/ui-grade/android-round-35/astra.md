Things **9.1 · 9.3 · 9.2 · 7.7 · 8.6 · 8.9 · 9.0**

BBEdit **7.7 · 7.5 · 8.1 · 6.5 · 6.2 · 7.3 · 7.6**

In order, Typography, Hierarchy, Spacing & density, Color & contrast, Iconography, Consistency & polish, Clarity. I opened and scored `things/02-project-headings.png` and `bbedit/30-settings-menus-and-shortcuts.png` before viewing PodList. Things' title, blue section headings and roughly 56 px task pitch make grouping almost effortless. Its pale boxes and trial text are weaker. BBEdit lines up commands and shortcuts at roughly 40 px pitch, with denser competing symbols and faint “click to set” instructions. These calibrate craft across postures. I used the Android references for conventions. No prior PodList score exposure. I ignored startup context and consulted no other PodList reviews, issues or history.

# PodList Android · Round 35 · Independent review

## Frame

- **Task** Find an Episode through Views or Library, decide what comes next, play it, and recover the listening position or an unfinished edit after interruption.
- **Target** Android phone (P), tablet (T), book foldable (F). English, Google APIs x86_64, SwiftShader, isolated emulator profiles. Device triples below use P/T/F order.
- **Era** Current Material 3 on Android 16 API 36 for platform evidence and API 37 APKsim for flat visual evidence. Frozen working tree based on `f98800b0`, debug 0.1.0, compile 37.2, target 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0. Local UI_Guidelines at `05ce726`, full audit.
- **Posture and audience** Listeners making brief, often one-handed transport decisions, with background playback and longer sessions organizing a private or on-device Library. Reward a calm player and dense, legible lists separately.
- **Nearest exemplars** Niagara for scanning a narrow list, BuzzKill for explaining a choice before commitment, Solid Explorer for contextual selection, Calendar for large-screen pane relationships and YouTube for tabletop transport.
- **Character and owner decisions** Keep Views, Playlists and Library as independent destinations, the term View, PodList blue and both artwork-led player sizes without visible names. The position fraction, transport and path to Entries carry extra weight. Full spoken identity remains essential.

## Flows and measurements

### Evidence register

All paths below are under `podlist-grading/android-35/`. App citations refer exclusively to `frozen/apps/android/app/src/main/kotlin/app/podlist/`, resources to the matching `main/res`, tests to the frozen sibling test trees and design to `frozen/docs/design/android.md`. I checked the APK digest beginning `017ff40a` against the full brief value, all 221 source hashes and all entries in the ten capture manifests. No mismatches.

I opened **799 indexed PNGs** as ordered contact sheets, plus **3 diagnostic PNGs**. I also inspected native-pixel crops and sampled original pixels. No indexed frame was assessed from its tree alone. Small labels, focus, roles, action bounds, exact time values and off-edge fragments also use JSON/XML. Only the selected crops received full-size manual inspection. The following inclusive ranges identify every image via the exact `png` column of `inventory.tsv` (first data record = 0, line = index + 2). Short citations below name the folder and filename prefix or index. Use action order, especially for lexically sorted suffixes.

| Set | P | T | F |
|---|---|---|---|
| sim/{target}/dark, light, setup | 0–27, 28–55, 56–58 | 240–267, 268–295, 296–298 | 476–503, 504–531, 532–534 |
| {target}/behaviour, dark | 59–69, 70–98 | 299–311, 312–338 | 535–551, 552–578 |
| editing, feedback | 99–118, 119–140 | 339–358, 359–380 | 579–598, 599–620 |
| large, lifecycle | 141–167, 168–171 | 381–407, 408–411 | 621–647, 648–651 |
| light, player | 172–203, 204–212 | 412–443, 444–452 | 652–683, 684–692 |
| probes, setup | 213–236, 237–239 | 453–472, 473–475 | 693–722, 723–725 |
| supplement/{target}, fallback/{target} | 729–731, 757–779 | 732–734, 780–798 | 726–728, 735–756 |

Additional images and trees were `diagnostics/out/setup/01-welcome`, `02-server` and `diagnostics/fold-block`. The 177 visual pairs supply settled light/dark content at normal type. The 622 emulator pairs include 36 references, 179 controls and 407 platform records. I used only emulator evidence for system edges, physical window coordinates, 200% type, inputs, focus and transitions. I excluded simulated system bars.

**Runtime check.** On each target I compared setup/03-first, light/11,32,41,50, player/02,03 and dark/02,12,26,31,33 with their mapped sim scenes in `comparison.tsv`. Recomputing the largest absolute rectangle-edge delta across 31 anchors per target gave **0.381 / 0 / 0.410 dp**. All anchors present, none above 2 dp. Sim can show an appearance Undo and a different clock. F4 can start above a different retained destination, and light Entry actions occur earlier in the sim tour. I kept each sequence intact. No material discrepancy required a visual substitution. The separate no-cover `fallback/` experiment has its own data and purpose.

**Flow evidence.** I used the supplied runs, including `input/{capture,tour,matrix,extras,probes,lifecycle,feedback}.py`, `toolbar.py`, `fallback.py`, profile run-info, action logs, tests and screenshot/tree strips. Measurements below are from those pairs and `comparison.tsv`. Coordinates are pixels from the upper left. Divide by 2.625 / 2 / 2.4375 for dp. I treated explicit navigation, scrolling, resizing and keyboard changes as requested. Unprompted moves over 2 dp count, including completions later than 500 ms. The recordings lack frame times. I can assess the measured endpoints and known delayed states only. No latency percentiles, five-run timing series or inferred timing from capture intervals.

| Profile | Actual working geometry and change |
|---|---|
| Pixel 7 | 1080 × 2400 at 420 dpi, about 411 × 914 dp. Rotation 0 → 1 → 0, 2400 × 1080 in landscape. Rail and one short pane, then bottom bar again. |
| Pixel Tablet | 2560 × 1600 at 320 dpi, 1280 × 800 dp. Rotation 0 → 1 → 0. Portrait is 800 dp wide with rail and one detail, then two panes again. Probes/10 → 11-window-request → 12-full really changes the task to (892,102)–(1668,1482), **388 × 690 dp**. Default stays open, Up starts at y118, bottom destinations end at 1482. The first title returns to (1236,410) after full screen. No visible desktop close button to test. |
| Pixel 9 Pro Fold | 2076 × 2152 at 390 dpi, about 852 × 883 dp flat/book, 2152 × 2076 tabletop at rotation 1, cover 1080 × 2424 at rotation 0, about 443 × 994 dp. Display and controls reflow on each change. |

### What actually happened

**Setup and local start.** Setup/01-welcome → 02-server → 03-first shows a device-only path, optional server, address example and populated Views on each profile. The first Fold attempt stopped before submission. The focused field contains `htttp://10.0.2` and `diagnostics/out/connect.log` times out waiting for the address. Grouped injection after clearing app data succeeded, as did the no-cover setup. In `original-probe.log` and `fold-original-probe.log` the phone and Fold each returned 10/10 correct rapid sequences and 10/10 correct pastes, field only. One real automation anomaly, unresolved cause. No physical typing, tablet repetition, rejected server request or demonstrated late overwrite follows from it.

Probes/20 → 20a shows the skippable guide at both sizes. At 200% on P, 20a1 opens the focused Add podcasts form with keyboard and example, 20a2 returns to the guide. After Hide, 20b/20c still offer Add podcasts. 20e → 20f → 20g opens the form, hides the keyboard while keeping the form, then returns to Views without the guide. The independent P fallback/14-after-hide → 15-direct-add → 15-1-back → 15-2-back confirms that order with keyboard true then false before Back. On all three, probes/21–24 shows empty Library, Add, the still-open field after Back and local Playlists. Settings → Help keeps Getting started reachable.

**F1 and F4.** Sim light and dark/10-playlists → 11-queue → 12-actions → 13-return → 14-paused shows the four-Entry Default list, contextual Add, Remove and Move commands, and the changed current Entry. Emulator light/11 → 12 → 12b takes Market Hours 2/4 to Deep Field 1/4. Play from here becomes Pause Episode and reverts. The mini button reads Play → Pause → Play. Expanded light/13 is already paused. Dark and large/10 can already show the retained Playlist. Their 13 → 14 → 15 confirms the transport change.

| Stable handle, before → playing → paused | P | T | F |
|---|---|---|---|
| First row action origin, light and dark | 786,558 | 2052,369 | 1803,527 |
| Next title origin, light and dark | 189,902 | 1236,582 | 1230,846 |
| First row action origin, 200% | 912,932 | 2198,575 | 1920,875 |
| Next title origin, 200% | 189,1550 | 1286,900 | 1205,1372 |
| Mini Play origin, light | 512,1967 | 1340,1414 | 1110,1926 |

All listed changes within a triple are **0 px**. At 200% the menu stacks under Play. The succeeding row stays put when progress appears. In player/, dark/ and large/01–07 the paused player opens Sleep (presets, custom Minutes and Start timer), returns, opens Entries, then 05a offers **Switch and play** with Commute 3 and Workshop 2. 05b dismisses back to Default. 06 returns to transport and 07 to mini. The chooser alone proves no switch. P player/05 and 05b retain Switch Playlist text at (802,394) and Play at (477,1990). The sim sequence 15-expanded through 20-mini supplies the paired visual states.

**F2 and F3.** Light/30–38 opens Deep Field (five Episodes), The quiet edge of the solar system, Resume, Share and Add, then the same Add sheet from the row. Active Default is preselected, and existing membership explains that moving keeps progress. Both routes preserve the list. At 200% the Play last hit box ends at y2295 / 1504 / 2035 on the corresponding Add sheets, above system navigation. P dark/21 arrives with no field focus or keyboard. 21a focuses Search Episodes and shows the IME. 21b keeps field focus with the IME gone. The deliberate tap matters. Light/40–44 opens Under 30 minutes, six Episodes shortest first, adds from the first result as far as the choice sheet, dismisses and returns. Dark/large 30–32 show View and return, no verified Add there. Sim/42-add separately shows that surface. Settings/Back restores Views. Editing/02–07 also visits Listening stats and the New View conditions, count and footer.

**F5–F6 and F9.** Editing/10–15 goes from 15 Episodes to one for `quiet`, opens detail, returns with the query and then exits. Search bounds at 12 and 14 match, (42,346,1038,517) / (1124,208,2244,338) / (1093,331,2037,490). Editing/22–26 keeps Weekend through rotation or closing the Fold, restoration and reopen. P landscape moves the field to (178,85,1602,326) beside Discard draft and Create Playlist above the IME. T portrait starts at (320,208), F cover at (39,347). The original Name boxes return. `extra.log` still shows 4860 / 5053 / 8117 after the kill attempt. Only the fresh lifecycle/02 → 03 establishes process death, with Outdoors and Name focus restored. PIDs before Home → after kill → reopened were 12025 → none → 12250, 12318 → none → 12530 and 16843 → none → 17076 in `lifecycle.log`.

**F7–F8.** Probes/02 long press gives one checked Episode, 03 Ctrl+A gives five, Select none and contextual Add, Mark Played, Star and Download. Back exits selection. From 04 → 05 the first title moves up 55 / 63 / 0 px. The Fold's ordinary scroll attempt shows no displacement. Entries → History → Listening Timeline → Entries at 07–10 shows an empty History with Show Entries and an explanation of finishing, then listening moments with a Rewind preview instruction. An empty History alongside listening moments is plausible. No rewind was submitted.

**Playback and posture.** Behaviour/02 → 03* → restored keeps Pause. XML clocks progress 0:22 → 0:29 → 0:35 on P and 0:23 → 0:29 → 0:35 on T. F flat → book → tabletop → cover → flat gives 0:29 → 0:43 → 1:12 → 1:27 → 1:47. Book Position starts at x1093 past the x1038 midpoint. Tabletop Position and Pause start at y1237 and 1442 below y1038. In 06–07* Deep Field survives, with the first Episode starting at x1093 → 1136 → 491 → 39 → 1093 on F. In probes/05a-tabletop → 05b-tabletop-scrolled the lower-pane title and count stay at y1052–1121 and 1121–1161, Search at 1048–1165. Counting galaxies moves from y1457 to 1364. Only 9 px of the first title remain at y1185–1194 while its Play target still spans 1162–1279. The clipped title sits at the scrolling viewport boundary, clear of the hinge. Probes/11,11a,11b,12 retains Default through closed, dark, large and open. Cover/14 starts with restored `quiet`. Appending produces `quietquiet` at 15–16 with zero results, two Clear search routes and unchanged (39,347,1041,506) field. A new successful single-word cover search was not demonstrated.

**Other input.** Behaviour/09–10 Tab goes Back → Subscription settings on P and Views → Playlists on T/F. In 11-hover the Play now surface changes from #FAF8FF to a tonal #D8D7DE area around the glyph. 11-right gives Play now, Add to a Playlist and Select Episode. The pointer shape and keyboard attachment event are unobserved.

### F10 and recovery

The following applies independently to each `feedback/` strip and its log. The exact filename suffix distinguishes the lexically inverted next/tab pairs.

| Input and frame | Result |
|---|---|
| 00-restored → 01-duplicate → 02-corrected | Outdoors → Default → Outdoors in focused Name. Inline `There’s already a Playlist called “Default”.` Create enabled → disabled → enabled. The field and trailing commit stay fixed. |
| 03-enter | Opens empty Outdoors, Entries focused. `Created Playlist “Outdoors”` and Undo. On T/F the directory also highlights Outdoors. |
| 04-undo, 04b-undo-settled | Ctrl+Z removes Outdoors from the directory. Trash has one Playlist. Focus returns to New Playlist, with a tooltip in the initial state. `Moved Playlist “Outdoors” to Trash` and Redo remain together. T/F show Default's empty preview with Open Playlist and Find Episodes. Neither pane claims Outdoors is still open. |
| 04c-after-snackbar | The bar is gone. `Redo creating Playlist “Outdoors”` occupies the reserved slot immediately before New Playlist. Focus stays on New Playlist. |
| 05-redo → 06-normal | Ctrl+Shift+Z restores Outdoors and focuses Entries. `Restored Playlist “Outdoors”` offers Undo, later `Undo: Created Playlist “Outdoors”` in the toolbar. |
| 07-contrast-requested → 08-normal-restored | Focus stays on Entries. The change and reversal are visible in pixels below. |
| 09-tab, 10-next, 11-reverse, 11a-light-next | History → Listening Timeline → History → Find Episodes after two further Tabs. Entries stays selected, with its own underline. |
| 12-dark-tab → 12-dark-next | Listening Timeline → Find Episodes, with a light focus outline against the dark control. |
| 13-large-tab → 13-large-next | History → Timeline, spoken Listening Timeline. The large sequence ends here. |
| 14-undo-again, 16-help, 17-shortcuts | New Playlist focused again, Trash 1, snackbar Redo still visible at 14. No toolbar Redo there, no frame 15 or demonstrated failed tap. Settings Help shows Getting started and Keyboard shortcuts. The sheet lists Ctrl+F/P/A/Z/Shift+Z and explains selection and text-field scope. |
| supplement/{target}/18-toolbar → 19-redone → 20-settled | P on directory, T/F with Settings still on the right. Toolbar Redo actually restores Outdoors, Trash 0, Undo in snackbar then toolbar. No focused node at 19 in these tap runs. Keyboard focus credit comes from 05. |

**Measured stability.** For 00–02 and the original/restored Weekend frames the Name rectangles are (42,346,1038,587) / (1124,208,2244,390) / (1093,331,2037,554). Create origins remain (679,1370) / (1968,752) / (1699,1235) across validation, ending 21 / 16 / 20 px above the IME edges at 1517 / 864 / 1372. New Playlist holds at (817,157) / (784,64) / (751,155) from 04 through 04c, even as the neighboring 48 dp slot fills. Toolbar Redo starts at x691 / 688 / 634 there and x691 / 2172 / 1949 at supplement/18. This change follows explicit navigation to another surface. The 03 Undo buttons end at y2105 / 1519 / 2053. At normal wide size the two panes' app actions share y64 / 155 (light/11 Settings and Back), with a common lower player boundary.

### Separate no-cover run

- **1-mini, 1-expanded, 2-mini, 2-expanded** give DF 1/4 with nested corners, then MH 2/4 with diagonal bands. The mini artwork and ordinal are a single named opener. Both expanded image descriptions expose the complete podcast, Episode and ordinal. Pattern distinguishes shows even without publisher artwork. The solid initials in the regular tour are actual WebP fixtures.
- **2a-before → 2b-error → 2c-recovered** retains Default, all four Entries and the MH mini player. Each `no-cover-server.log` has a 503 for `/api/sync/pull?since=26`, then a 200 on the next such pull. The inverse bar says “The server couldn’t sync. Showing local data.” Try again ends at y1916 / 1375 / 1878, above the mini player. Each `fallback.log` reports retry present. It clears on recovery. The retry script allows a resume fallback, so I credit visible recovery without asserting a particular request was caused solely by the button.
- **3-ctrl-p → 4-ctrl-p** shows Pause then Play. **5-ctrl-f → 5a-key-r → 6-search-list** brings up a focused empty Library search with 15 Episodes. R without a tap yields `r` and 12. Delete restores 15. The field retains the F5 rectangle. Results move down by one action row as Save as a View appears on typing. The input stays put.
- **7-insert → 8-inserted → 9-player → 10-queue** adds Who sets the price of rice? via Play next. Default is selected. The existing-entry warning belongs to Commute. `Added 1 Entry to “Default”` with Undo, the shipping-container Episode at 2/5 and rice third agree.
- **11-switch → 12-switched → 13-confirm** changes the heading to Commute and the actual Episode to rice, MH 1/3, two next, Pause, 22:04 → 22:07 / 22:08 / 22:08 in XML. Remaining time reflects the shared silent fixture. Undo still names the earlier addition to Default. All three logs have IME false in Entries and after switching. F explicitly pauses before **14-collapse → 15-reopen → 16-entries**, retaining Commute, rice first, Play at 22:15 and no IME. The static fixture cannot verify audible continuity, feed durations or production sync.

### Pixel and accessibility audit

I compared opaque interior foreground and local background pixels using linearized sRGB luminance and (lighter + .05)/(darker + .05). I excluded disabled and decorative detail. Targets are 4.5 for ordinary text, 3 for large text and necessary non-text detail. These are samples, with no measured failure among the required pairs.

| Sample, indices or folder | Pixel pair or measurement | Ratio |
|---|---|---|
| Light first title and Play glyph, 30/270/506 | #1B1B21 on #FAF8FF | 16.27 |
| Current Entry, same light and 2/242/478 dark | #2B50C8 on #EFEFFC, #B8C4FF on #1A1C23 | 5.97 / 10.03 |
| Dark current title and Play glyph | #E4E1E9 on #1A1C23 | 13.16 |
| P Search Episodes 41/13 and Resume 42/14 | #46464F on #FAF8FF and #C7C5D0 on #121318, white on blue and #002781 on #B8C4FF | 8.86 / 10.89 and 6.81 / 7.70 |
| Expanded inactive track and thumb, player/02 and dark/02, all | #777680 and blue on #F4F3FC, #918F9A and pale blue on #1A1B23 | 4.07 / 6.18 and 5.39 / 10.11 |
| Selected progress baseline, probes/03 | #666672 on #DFE1F9, center y1127 / 801 / 1054 at x993 / 2199 / 1992. F's #C4C5D9 is a feathered edge. | 4.39 |
| Directory selection stripe, T/F 429/669 and 327/567 | Blue on #DFE1F9, pale blue on #434659 | 5.28 / 5.48 |
| Feedback/06 → 07, focused Entries on all | #2B50C8 on #E5E7F9 → #002781 on #E1E3F2. Whole-image pixels changed 51,173 / 43,645 / 62,595. After 08 only 6 / 0 / 57 differ from 06. | 5.55 → 10.25 |
| Find Episodes focus ring and text, feedback/11a and 12-dark-next | #171B2C on #CACDE4, #DFE1F9 on #535669. A separate foreground outline indicates focus. | 10.87 / 5.61 |
| P duplicate at 120, all fallback/2b | #BA1A1A on #FAF8FF, #F2F0FA and #B8C4FF on #303038 | 6.13, 11.60 / 7.71 |
| Both fallback player sizes | White on #274BAA and #874021. Decorative corners are redundant. Expanded ordinal has its own opaque inverse surface. | 7.86 / 7.54 |

**Names and clipping.** I scanned clickable virtual nodes in sim JSON and app clickable or long-clickable nodes in emulator XML for text or description on the node or in its subtree. Counts are occurrences across captures, including repeated states. A named subtree alone cannot establish the spoken utterance.

| Check | P | T | F |
|---|---:|---:|---:|
| Sim clickable / blank | 1258 / 0 | 1712 / 0 | 1687 / 0 |
| Emulator actionable / blank candidates | 3089 / 1 | 4209 / 19 | 4568 / 7 |
| At viewport or keyboard edge | 1 | 19 | 7 |
| Confirmed fully exposed unnamed actions | 0 | 0 | 0 |

The 27 blank actionable candidates are P 104, T 299,300,312,320,335,337,339,343,345,351,407,437,441,443,444,452,794,795,797 and F 545,586,636,640,642,701,751. For example P 104 has 29 px left at the editor footer. T 794's expanded target begins at 862 against list bottom 864. F 586/751 begin at 1361 against bottom 1372. Full target height there would misclassify 2 or 11 visible px as an entire row. Check whether TalkBack can land on those fragments before assuming them harmless.

I also checked focusable and checkable nodes, fields and progress roles. Per device the 32 blank radio and 10 blank checkbox children are passive. The independently focusable Settings Volume boost row is named, checkable and off (98/407/580). F1 Play and Entry actions are independent Buttons of 126 / 96 / 117 px square (48 dp). Selection gives five checked Episode parents in probes/03, with passive checkbox children. Add uses a checked group row and radio child. Entries is selected independently of focused History. Position and the SeekBar share bounds. The 116 / 88 / 107 px semantic heights are about 44 dp, while `PlayerPresentation.kt:483–515` requests at least 48 dp. The XML does not establish the real touch expansion or announce the range value. The code provides a time state description. No confirmed missing control role or state in the sampled groups. Live speech, traversal and the seek hit area remain open.

### Implementation evidence and limits

The supplied `tests.txt` reports six passes per profile. `UiStabilityTest` checks independent names, role, click, focus and target size across unmerged and platform trees at 1×/2×, plus first progress and adjacent controls. `SheetFeedbackTest` checks reserved feedback above Done and withheld pending work in a light normal-size case. The 63 passing cases in `checks/TEST-app.podlist.AdaptiveLayoutTest.xml` include assertions in `AdaptiveLayoutTest.kt:778–839,866–937,972–1083` for hinge bounds, selected detail through size changes, delayed search replacement, retry without moving Play and transport placement. For example the simulated horizontal gap has list bottom ≤376 and detail top ≥388 with common horizontal edges. These are component tests. They do not establish physical hinge feel or frame performance.

- `SearchScreen.kt:28–46,64–101` drops actions on query change, retains results on same-query refresh, debounces 150 ms, evaluates on IO and guards clearing a submitted draft. The slow/latest test completes the superseded request first. This supports stale-result handling, without a full live delayed edit/sync test. `AddPodcastsScreen.kt:53–103` cancels and versions lookups, but an edit alone leaves the last completed directory results actionable until a new submission. Check the previous query's Subscribe targets after editing, especially after clearing the field.
- `ServerScreen.kt:21–41` reconciles a remembered TextFieldValue from separately collected text and selection. `AppModel.kt:305–337` writes through immediately and version-guards recovery. An older collected value could replace a newer local composition. That is a hypothesis to instrument, without a demonstrated causal link to the bad injected address.
- `PlayerPresentation.kt:483–515` keys incoming progress by Episode identity but keeps an unkeyed drag value. The thumb and semantic time use the drag while the visible clocks use committed position. `AppModel.kt:164` seeks the active controller. Test a track transition during a held seek. Guard release by Episode and drive both clocks from the preview if confirmed. No drag was recorded.
- The permanent footer, stable action slots and database work on IO support the observed geometry. No evidence here establishes the response within 200 ms, keystroke latency, hitch rate, startup time or release footprint. The APK, synthetic audio and tests cannot measure those.

## Cross-screen inventory

Each row covers the observed variants on all three devices unless qualified. “None” means none seen in the audited path. **Bar** means bottom inverse snackbar above persistent chrome, light action text. **History** means the bar's Undo/Redo followed by a neutral curved arrow in the active top bar. **Hint** means neutral supporting text beside its subject. **Recovery** means inline tonal pill below an empty message. **Blue** includes the pale dark-mode equivalent. **Sheet** means bottom Material surface over a scrim.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome / Server | Populated Views replaces form | None submitted in diagnostic | Local or server, center stack | None | Address outline with label | None | Filled blue Start on this device, then trailing Check and connect | Hint below choice, HTTPS example under field |
| Views / first run | Hide reveals directory | None | None | History when available | No Subscriptions yet + Add podcasts recovery, or No matches + blue Edit this View before Latest | None | Add podcasts beneath first guide step, later top + for New View | Numbered Getting started, blue Hide top right |
| View / New View | Live neutral match count at footer | None | Conditions, inline values | Discard draft in footer, no Undo exercised | None | None | Row Add/Play at end, filled Create View bottom end in editor | Hint under Show Episodes where |
| Library / Add podcasts | Results or selected detail | None | None | History when available | No Subscriptions + Add podcasts recovery | None | Top + then field-end Find podcasts | Name and feed example under field, wider pane has import guidance |
| Podcast / Episode | Green checked subscription, progress and Resume | None | None | History when available | None | None | Row-end Add/Play, filled Resume below title in detail | Blue Show podcast details, Show notes below actions |
| Library Search | Count above results | None | None | History after insertion | F zero matches + inline Clear search recovery | None | Top field with end clear, Save as a View underneath | Hint to try another word |
| Add to a Playlist | Bar “Added 1 Entry to …” | None | Sheet, selected radio, Playlist choices, Play next/last | History | None | Scrim while choosing | Paired tonal pills at bottom end | Hint under affected Playlist about keeping progress |
| Playlists / New Playlist | Bar “Created Playlist …” | Red duplicate under Name | None | History | Trash count in directory | None | Top + then filled Create Playlist bottom end, beside Name in short P | Floating Name, Discard draft beside commit |
| Entries / History / Timeline | Blue current marker, count and progress, restored item selected | Sync bar, local data + Try again | None | History, bar reports move to Trash or restoration | No Entries + Find Episodes, No History + Show Entries | None | Row-end transport and menu, tabs at top | Rewind consequence hint above moments |
| Mini / expanded / Entries | Fraction, Play/Pause, clock, active Playlist heading | None | Switch and play anchored menu with counts | History on expanded surface | None | None | Central transport, trailing Playlist icon or labeled Entries | Date and next count, action tooltips |
| Sleep | None | None | Sheet of presets or custom Minutes | None | None | Scrim | Start timer, blue bottom end | Start immediately over presets |
| Settings / stats / shortcuts | System default value and contrast response | None | None | History can refer to prior edit | None | None | Section rows, shortcuts sheet Done below list | Inheritance hint, stat info icons, Help and shortcut scope |

**Mismatches.** Related queue controls give the Playlist name and remaining count in mini, “Entries · 3 next” in expanded and “4 Entries” beside Switch Playlist. The counts reconcile, but the first control never says it opens the Playlist. This recurs across light, dark and enlarged player/01–07 equivalents. F10 05 → 06 and supplement/19 → 20 shift from “Restored Playlist” to “Undo: Created Playlist” for the same object. T/F additionally move the durable action to whichever pane owns the top bar (04c vs supplement/18). These cost clarity and stability. The different scopes of field validation and global sync justify inline red versus an inverse bar. No same-kind primary commit changes region unexpectedly. No measured FLOW failure.

## Checklist

The group plus two-digit suffix is the full core ID. This is the P ledger. T and F each change **FLOW-05** and **SIDE-04** from N/A to pass. There is no separate Android checklist. Passes refer to the tested states and directly inspectable implementation, with partial limits above. N/O marks applicable checks lacking adequate evidence. N/A excludes features or structures outside scope.

| Group | Pass | Fail | N/O | N/A | Basis |
|---|---|---|---|---|---|
| FLOW | 01, 02, 04, 06, 07 | — | 03 | 05 | Measured strips above. The toolbar reappears without displacing New. No lost focus from validation or late notice. Follow-ups visible. No orphan section or vanishing helper in sampled states. Create actions share the trailing edge. 05 passes on T/F for the paired bars, no peer panes on P. 03 lacks an end-to-end late completion against newer input. |
| KEY | 04, 08 | — | 01, 06, 07 | — | Tab and reverse traversal, outlines, Name and Ctrl+F focus, Help sheet. All-key routes, international layouts and paging keys unverified. |
| DLG | 01, 02, 03, 07, 09 | — | 04 | 05 | Download permission rationale in IncomingContent.kt:40–46 explains the request, Continue and Not now. Short-height search is an explicit editor. Done and Back/dismissal, anchored one-level switcher and row menus. Esc untested. No destructive default alert. |
| CTRL | 02, 03, 04, 06, 07 | — | 05, 08 | — | Checked selection, floating field labels, width caps, duplicate-name guard, scoped Search and directly exposed main actions. Press and long-operation cancellation unverified. |
| LIST | 01, 02, 03, 06 | — | 04, 07 | 05 | ListeningStatsScreen.kt:84–91 provides the dated table and headers. Named lists, ViewEditor.kt:202 sort choices and selected rows/radios. Dense table running state and keyboard arrows unverified. No expandable outline. |
| DATA | 01, 04, 05 | — | 06 | — | F6/F9 and F10. HistoryActions.kt:35–107 groups typing, records inverse edits and re-reveals content. One level directly exercised both ways. BrowsingState.kt saves keyed anchors, but nonzero scroll and selection through process death remain untested. |
| DRAG | 01, 03, 05 | — | 06 | — | EntryDragging.kt:95–199, AppModel.kt:246 onward and PlaybackActions.kt:112–117 provide a moving pinned row, insertion rule, cancel reset, stale feedback, inverse and menu alternative. SettingsScreen.kt:70–91 accepts an OPML drop for preview. Sustained autoscroll and retained destination under load need a run. |
| PTR | — | 04 | 03 | — | Shape unverified even where right-click works. 04 minor, mini Playlist tooltip gives state without the action. |
| APPEAR | 03, 04, 09, 10 | — | 05, 11 | — | Paired themes, responsive contrast tokens and measured edges, coherent Material shapes and control separation. Reduced motion and intervening loading frames unobserved. |
| TYPE | 02, 03, 05, 07, 08 | — | 06 | — | System face, scalable roles, multiline title and metadata, short initials, typographic quotes and true minus. No representative long prose corpus. |
| COPY | 01, 02, 03, 04 | — | — | 05 | Specific recovery, scoped verbs, consistent domain capitals and useful empty actions. Mini tooltip counted once under PTR. No generated content. |
| AX | 02, 05 | — | 01, 04 | — | Text, checks, shapes, current marker, transport state and visible time. Full spoken roles/values and assistive operation unverified. AX-05 covers player cues and controls, publisher transcripts outside this fixture. |
| START | 02, 03, 04, 05, 06 | — | 01 | 07 | Skippable guide, return path and Settings help. AndroidDownloads.kt:118, AppModel.kt:129–135 and IncomingContent.kt request notification access in the download flow with a reason. Local use needs no sign-in. Launch timing unverified, no account creation. |
| EDIT | — | — | 02, 05 | — | Injected R/Delete and address paste cover a subset. Copy feed address and system sharing exist in source. Complete selection commands and copy representations untested. |
| WIN | 03 | — | — | — | P rotation, T measured resize, F cover and postures, 200% actions. |
| TOOL | — | — | — | 06 | No user-hideable toolbar or utility panel. The dismissed guide is covered by START-02. |
| SIDE | — | — | — | 03, 04 | Automatic collapse only. 04 passes on T/F for the selected parent in paired panes, no adjacent navigation pane on P. Root preview explicitly identifies its source without selecting one. |
| SET | 01 | — | — | — | Global defaults in Settings, Playlist and Subscription controls local, speed and sleep in player. |
| RESP | — | — | 01, 02 | — | No frame-timed input, typing or motion runs. |
| FOOT | — | — | 02 | — | No representative instrumented scroll or hang trace. |

| Target | Pass | Fail | N/O | N/A | Verified / applicable | Coverage |
|---|---:|---:|---:|---:|---:|---:|
| Phone | 49 | 1 | 23 | 8 | 50/73 | 68.5% |
| Tablet | 51 | 1 | 23 | 6 | 52/75 | 69.3% |
| Foldable | 51 | 1 | 23 | 6 | 52/75 | 69.3% |

All 81 IDs accounted for per target. **PTR-04 minor** is the only verified failure. No verified blocker or major. These coverage figures include failures in the numerator.

## Platform fit

**Side by side before scoring.** On phone, Niagara's 02-home-plum has a clearer single line of attention. PodList needs the second line and trailing commands for time, queue and progress. Unlike the generous action explanations in BuzzKill 01, the mini Playlist glyph asks the listener to infer what will happen. On tablet, Solid Explorer 01-selection-context-menu similarly layers check, count and command context. Calendar 02-week-with-month-pane gives most width to the active task. PodList's 592 dp detail cap favors reading, though it leaves the empty preview detached. On Fold, Calendar 01-month-with-event-detail makes room for both panes but is less explicit about which source row is open. PodList keeps the parent stripe. YouTube 04-tabletop is the closer physical analogy for separating the focal content and controls. These are task comparisons across releases. No exact current Google phone twin was available. I found no imported platform chrome. The unfamiliar cues are the playlist/play glyph and history scope, both local design choices.

S means pixels, R the supplied running emulator sequence on the named profile, B accessibility tree or bundle evidence, C frozen implementation. Verdicts cover demonstrated parts. Unverified integrations receive no assumed credit. Dashes are outside the target's signal set.

| Signal | P | T | F | Evidence and limits |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | S light/10,11,30,40. Three destinations, Up inside, root actions separate. Rail replaces bar with width. |
| L2 Visual language | Adapted | Adapted | Adapted | S sim/11,15,16,33,42. Material type, sheets and roles with custom player, blue and artwork. Queue symbol less immediate. |
| L3 Density, text, frame | Adapted | Adapted | Adapted | S/R light and large F1–F4, F6. 48 dp row controls, 12 sp minimum text role, 200% stacking, IME clearance. Seek hit expansion unresolved. |
| B1 System navigation | Adapted | Adapted | Adapted | R F2, F5, F7, guide and nested player returns. C AdaptiveFrame.kt:155 and PlayerPresentation.kt:205 handle pane and predictive player Back. No edge-cancellation trace. |
| B2 Preferences and access | Adapted | Adapted | Adapted | R/B normal, dark, large, feedback/06–13. C MainActivity.kt:233–253 follows System, listens to contrast, resolves resource strings. Only English, no live speech. |
| B3 Surfaces and lifecycle | Native | Native | Native | R F9 restored draft. S Share Episode. C Sharing.kt uses ACTION_SEND chooser, AndroidDownloads.kt creates a channel and asks in context. Chooser and notification delivery unexercised. |
| L4 Uses window | — | Native | Adapted | S T light/31 and 33, F light/31 and 33. Separate rail, directory, bounded detail and centered Add. At 200% F rail expands from 195 to 268 px and directory yields space. |
| B4 Input parity | — | Adapted | Adapted | R behaviour/09–11, F7, F10 and fallback/3–6. Genuine hover, right-click, shortcuts and focus. Keyboard attach, pointer zoom and stylus N/O. |
| B5 Windowing and transfer | — | Adapted | Adapted | R T probes/11–12, F window changes through cover and tabletop, C simulated live resizing and Settings drop receiver. Desktop caption, freeform on F and actual file transfer N/O. |
| B6 Connected displays | — | N/O | N/O | No external display move. The cover transition tests a different capability. |
| L5 Fold-aware layout | — | — | Adapted | S/R behaviour/03 and 07, probes/05a–b. Art and transport split at the fold, lower app bar below the boundary. |
| B7 Continuity | — | — | Adapted | R F6 Weekend, active transport and Deep Field through postures. No proof of nonzero scroll surviving a refold or physical feel. |
| B8 Cover and inner displays | — | — | Native | R probes/11–16 and behaviour/03-2,07-2. Genuine compact reflow, cover bottom bar and full outer search, return to paired panes. |

## Scores

Scores use the Strong anchor (7.0–8.9) unless marked Exemplary (9.0–10). Stability is partial, in light / dark / light 200% order, based on the measured strips. The contrast change is a light-state probe. The lowest stability band limits Consistency & polish to 8.9 on each target. PTR-04 maps to Interaction & feedback and carries no numerical cap. There is no major 6.9 or blocker 4.9 cap. N/O items do not lower a ceiling. Behavioral judgments are partial wherever the signals above are unobserved. Platform fit weights Behaves twice. Overall is a holistic judgment made last.

### Phone

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.5 | MainActivity.kt:214–230 gives 20/28 sp titles, 17/24 rows, 14/21 metadata and 12/18 clocks. Long titles survive enlargement. The row's state and time can occupy nearly as much space as the title. | hierarchy |
| Hierarchy | 8.2 | Resume dominates the quiet detail, and the Current Entry line beats the surrounding rows. On Views the separate suggestions start almost immediately after the repeated first View. | content-first |
| Spacing & density | 8.1 | Aligned 16 dp margins, predictable 48 dp pitch, clever landscape draft. At 200% Under 30 minutes fits just two complete results above persistent controls. | craft |
| Color & contrast | 8.7 | Excellent primary and metadata separation, adaptive rings and blue progress. The faint resting tonal Play surround relies on the strong glyph. | color-restraint |
| Iconography | 7.8 | Familiar 15/30 and Play symbols. The tiny playlist/play symbol sits among transport actions and has two plausible readings. | conventions |
| Consistency & polish | 8.2 (stability 8.3 / 8.4 / 8.2) | F1 has zero drift in all three strips. F2 sheets agree and the 200% editor keeps the commit reachable. Mini wording differs throughout and F10 changes tense and scope after restoration. | stability |
| Clarity | 7.6 | Explicit duplicate and recovery copy, meaningful guide and membership hint. Same-show artwork makes the least explicit control especially consequential on compact screens. | plain-language |
| Platform fit | 8.5 | Looks 8.7, Behaves 8.4, (8.7 + 16.8)/3. Convincing Android bars, Back through keyboard and draft recovery. Player access is less conventional than the rest. | conventions |
| Interaction & feedback | 8.2 | F7, F9, F10 and fallback retry make reversibility credible. The action behind the mini tooltip takes interpretation. | forgiveness |
| **Overall** | **8.2** | A quick path from View to playback and reliable recovery on a narrow device. Identifying and reopening the active queue is the weakest link. Lowest 7.6 gives a 9.6 ceiling, nonbinding. | content-first, discoverable-commands |

### Tablet

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.6 | Compact readable one-line titles in 270, clear subordination in 281, and enlarged editor labels. Small supporting text recedes across the broad player. | hierarchy |
| Hierarchy | 8.3 | Selection stripe and real queue sit together. The spare-pane preview and full detail share nearly the same title and row treatment despite different commands. | content-first |
| Spacing & density | 8.4 | The 1184 px column and 1120 px Name field keep reading bounded. Portrait 302 has a long pause between its heading and centered artwork. | craft |
| Color & contrast | 8.8 | Selected stripe, 4.39 progress baseline, checkmarks and distinct outline survive changes in focus. A pale preview tint is less immediate than the full queue's edge. | accessibility |
| Iconography | 8.0 | Rail pairs, sliders, gear and contextual check states distinguish neighboring scopes. Playlist/play and the unqualified history arrow still need interpretation. | conventions |
| Consistency & polish | 8.1 (stability 8.0 / 8.4 / 8.2) | High spatial agreement in F1, F2 and both panes. Light 365 vs 732 puts the same persistent Redo 1484 px farther right after visiting Help. | stability |
| Clarity | 7.8 | Visible parent and selection count help. The restored/created wording and settings-pane history scope matter more here than on P. | plain-language |
| Platform fit | 8.7 | Looks 8.9, Behaves 8.6, (8.9 + 17.2)/3. Bounded panes, compact resize, hover, context menu and keyboard flow work together. Global history looks local. | adaptability |
| Interaction & feedback | 8.4 | Powerful paired selection and real right-click, visible Undo and recovery. The durable history command requires finding a new owner after navigation. | user-control |
| **Overall** | **8.4** | A strong workspace for building Playlists without losing the directory. The least clear moment is deciding what the right-hand history arrow will affect. Lowest 7.8 gives a 9.8 ceiling, nonbinding. | direct-manipulation, conventions |

### Foldable

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.3 | Scalable two-line queue headings on the cover, readable compact count below the fold and full spoken Timeline label. At 200% the narrow directory wraps heavily beside detail. | hierarchy |
| Hierarchy | 8.2 | Book and tabletop separate content from control convincingly. A scrolled action can outlive its visible title in the short lower pane. | content-first |
| Spacing & density | 8.0 | Width goes back to detail at 200% and the cover uses a real compact layout. The lower pane in 702 leaves a 9 px text fragment above metadata. | craft |
| Color & contrast | 8.7 | Strong directory marker, visible progress center and focus ring. The very thin track loses some apparent weight at fractional density. | accessibility |
| Iconography | 7.9 | Distinct rail states and the predictable search symbol in tabletop. Mini Playlist and unlabeled history scope share the other targets' ambiguity. | discoverable-commands |
| Consistency & polish | 8.2 (stability 8.2 / 8.4 / 8.1) | Active transport, selected detail and draft all return across layout changes. F1 controls hold in every appearance. History wording, mini terminology and tighter large rows hold it below exemplary. | stability |
| Clarity | 7.7 | Cover Search explicitly explains how to recover from zero results. A restored query can be easy to append to, and a same-show switch on the cover still depends on fraction and date. | plain-language |
| Platform fit | 8.8 | Looks 9.0 (Exemplary), Behaves 8.7, (9.0 + 17.4)/3. Deliberate opposing book regions, lower transport and genuine cover layout make the visual adaptation reference quality. The playlist action remains harder to infer across surfaces. | adaptability |
| Interaction & feedback | 8.4 | Pause persists across four transitions. The second Entries visit and keyboard-free switch are convincing. Less certainty about which partially scrolled row a command belongs to. | feedback |
| **Overall** | **8.3** | An effective posture-aware listening surface with unusually good continuity. Identifying the exact item at compact and scrolled boundaries still takes extra attention. Lowest 7.7 gives a 9.7 ceiling, nonbinding. | adaptability, hierarchy |

## Ranked findings and next step

1. **Minor defect · P/T/F · PTR-04, discoverable-commands.** In `{target}/player/01-f4-01-base` and `07-f4-07-mini`, the trailing 48 dp Button says `“Default” · 3 Entries after the current one`. The icon contains a play triangle, yet the command opens the active Playlist. `PlayerPresentation.kt:126–134,237` passes the status plural from `res/values/strings.xml:335` to `ActionIcon`, which reuses it as the tooltip in `EditorComponents.kt:276–280`. The control has an accessible name. The missing piece is the verb. Start with `Open Playlist “Default” · 3 next` and a list-only glyph. Preserve the count and separate focus target. This is the nearest case of **Mystery-meat navigation**, contrast ICON-03. BuzzKill's useful precedent is naming the result before activation.
2. **Design cost · P/T/F · character and clarity.** Compare `fallback/{target}/9-player` with `12-switched` and `13-confirm`. The same MH pattern occupies the same 804 / 1024 / 863 px square for two distinct Episodes. Playlist, fraction (2/5 → 1/3) and date (Nov 3 → Nov 6) change, and the accessibility tree identifies the Episode in full. A sighted listener must assemble these cues. Keep the artwork and use the existing date and ordinal as a consistent adjacent pair where space permits. Avoid encoding Episode identity by color alone.
3. **Minor inconsistency · all, strongest on T/F · stability and feedback.** `feedback/04c-after-snackbar` vs `supplement/{target}/18-toolbar` changes Redo x by 0 / 1484 / 1315 px across surfaces. `19-redone` → `20-settled` changes Restored to Created. `SubscriptionRefreshStatus.kt:68–104` formats the original history message in the current bar. Keep a single reserved slot, but use a prospective command such as `Undo restoring Playlist “Outdoors”` after restoration. Keep the target in the tooltip even on Settings. No duplicate or broken Redo was observed.
4. **Design opportunity · F · hierarchy.** In `fold/probes/05a-tabletop` → `05b-tabletop-scrolled` nearly all of the first title has passed under the pinned heading while its Play target remains. The lower list clips text and action independently. Try associating each repeated Play/Add tooltip with its Episode on list rows and keeping the title and action top edges closer in short mode. Do not force scroll snapping. This is a boundary trade-off, with no evidence of a lost Episode or unusable control.
5. **Verification priorities, unscored.** Reproduce the single malformed Fold setup with recorded input, selection and model revisions before changing the editor. Probe a held seek across a track change and an edited directory query with old results as described above. Check clipped focus stops, the effective seek target, actual announcements and external displays. Physical performance, timed typing, live speech, hinge feel and production media remain N/O.

**One design target for the next pass is clarity of the active object and action.** No major or blocker overrides the lowest category. Compare these small changes beside the current screenshots, holding data, appearance, scroll and posture constant.

| Priority by device | Better side-by-side result | Benefit and regression guard |
|---|---|---|
| P · mini Playlist opener | At 1/4 and 2/5 the end symbol reads as a list. Its tooltip starts with Open Playlist and names the destination. The center button alone implies playback. | Clarity and iconography improve. Retain four 48 dp buttons, artwork, ordinal and complete spoken identity at 200%. |
| T · history scope | With Settings open beside Playlists, the right-hand arrow explicitly identifies Outdoors and the same operation before and after snackbar dismissal. | Clarity and consistency improve. Keep one history action, intact focus and fixed toolbar neighbors. Longer text must wrap in the tooltip. |
| F · item identity through posture changes | The 2/5 → 1/3 change is recognizable next to the existing date in book and cover. At the 05b scroll point each repeated action identifies its Episode on demand. | Clarity improves without visible player names. Preserve transport clearance, the pinned count and lower-pane scroll range. Check the date does not crowd 200% controls. |

Recommendations only. No build, recapture, device action or app change.
