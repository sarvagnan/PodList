| Calibration, before PodList | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---:|---:|---:|---:|---:|---:|---:|
| Things · 02-project-headings.png | 9.1 | 9.3 | 9.0 | 8.1 | 8.6 | 8.9 | 9.1 |
| BBEdit · 30-settings-menus-and-shortcuts.png | 7.6 | 7.3 | 7.8 | 6.9 | 6.2 | 7.1 | 7.8 |

Things’ roughly 56 px task rhythm and distinct blue headings make grouping almost effortless. The trial text is faint. BBEdit keeps two dense columns aligned and exposes commands directly. Clipped names, mixed pictorial detail and pale shortcut hints cost it precision. Visual calibration only. No prior PodList scores seen, no startup memory used.

## Frame

- **Task** Find an Episode through a View or the Library, place it in a Playlist and listen. Change the queue, recover from mistakes and adjust playback without losing place.
- **Targets** Pixel 7 phone (P), Pixel Tablet (T) and Pixel 9 Pro Fold (F), including its cover. Results below use P / T / F order.
- **Era** December 2026 Android, target 37, min 34, compile 37.2, Compose BOM 2026.09.00, Material 3 1.4.0. Judge actual Android 16 API 36 system behavior. API 37 APKsim supplies flat settled visuals only. No requirement to adopt every Expressive treatment.
- **Posture** Brief, often one-handed decisions around background listening. Longer queue and filter editing sessions benefit from keyboard and simultaneous context.
- **Audience** First-time local listener through habitual queue curator, with an optional private server.
- **Nearest exemplar** Things for list rhythm, BBEdit for discoverable expert commands. Android comparisons below govern fit. Method and anchors from local UI_Guidelines 0c0e8dd.
- **Character and owner decisions** Keep exactly Views, Playlists, Library, the name View, PodList blue (#2B50C8 in light), artwork-led players without visible names and their compact position/progress cues. The initial View rules teach the term. Artwork rewards familiarity but two Episodes from one podcast can look alike. A spoken title only helps people using that channel. Preserve direct Episode access and readable date, duration and ordinal.

## Flows

### Evidence and limits

All paths below are relative to `podlist-grading/android-39/`. Source references are **only** in `frozen/`, principally `apps/android/app/src/main/kotlin/app/podlist/`, the corresponding test trees and `docs/design/android.md`. I checked the listed manifest hashes including the assertion supplement and verified 2,141 listed file digests including source, with no mismatches. The input APK and the retest’s APK and installed base hashes on all three profiles agree at `4f9b69084efc1e03316b15a80c53337e5d0643f32a6e29003a1b4fe73327d39e`, debug 0.1.0.

I opened **all 910 PNGs** in indexed groups as contact sheets, with larger views, original-pixel crops and pixel sampling for detailed checks. This is not a 1:1 inspection of every pixel of every frame. Scanned the paired 733 XML and 177 Compose JSON trees. Tree-only observations include exact accessible names, focus and checked flags, action ownership, some clipped nodes and bounds. Logs establish inputs, insets, rotation, network responses and PIDs. A tree cannot establish legible ink, spoken output or frame timing.

| Target | Main emulator | Other emulator | APKsim | Images reviewed | Initial px, density and approximate dp |
|---|---:|---:|---:|---:|---|
| P | 181 | 63 | 59 | 303 | 1080×2400 at 2.625, 411×914 |
| T | 177 | 59 | 59 | 295 | 2560×1600 at 2, 1280×800 |
| F | 191 | 62 | 59 | 312 | 2076×2152 at 2.4375, 852×883. Cover 1080×2424, 443×994 |

**Image key.** The exact set is every PNG row in `inventory.tsv`. In the traces, folder/number denotes the unique numbered PNG stem and matching tree for each target, including lettered steps when noted. Ranges include existing steps only. Main folders are under `<target>/`, separate runs under `{supplement,fallback,settings,audio,trim,reveal}/<target>/`. For `sim/<target>/` I used setup/01–03 and both light and dark sets of 00-start, 10-playlists, 11-queue, 12-actions, 13-return, 14-paused, 15-expanded, 16-sleep, 17-return, 18-entries, 19-player, 20-mini, 30-library, 31-podcast, 32-episode, 33-add-from-detail, 34-return, 35-podcast, 36-add, 37-dismiss, 38-directory, 40-views, 41-view, 42-add, 43-return, 44-views, 50-settings and 51-return.

Compared setup/03, light/11,15,16,32,41,50 and dark/12,15,36,41,50 with their mapped references in `comparison.tsv` per profile. All 31 rectangle comparisons per target present. Largest absolute edge differences **0.381 / 0 / 0.410 dp**, below 2 dp. For example P “New this week” y346 vs 345 px. No material content discrepancy requiring a flow substitution. Simulated bars cover the bottom, the in-app theme action can add Undo and clocks differ. Counted each visual once. All transition pairs, platform edges, focus and large type below use emulator sequences throughout. The no-cover folder named fallback is an independent experiment.

Inputs include `input/{capture,connect,tour,matrix,extras,probes,lifecycle,feedback}.py`, the supplemental scripts and each run’s logs, including run-info.txt, light.log, matrix.log, extra.log, probes.log, lifecycle.log and feedback.log. Measurements below come from the named strips and their trees in physical pixels unless specified. Inventory and comparison files are indices and static comparisons, not a timed trace. No new runs. No forced out-of-order response or timed five-run sample. Apply the 2 px tolerance to like states. Deliberate navigation, keyboard, resize and reflow are separate states. No sampled unprompted core displacement over tolerance. Intervening frames, exact 500 ms attribution, p75, frame pacing and typing latency are unknown.

### Main paths and geometry

| Strip | Result and measurements |
|---|---|
| setup/01–03, light/00 | Local start and Connect both available. Server address has its own label and example, focused field widths 996 / 1056 / 1287 px. Populated Views shows New this week, Under 30 minutes and Starred. Wide layouts expose latest Episodes alongside. Mini player already at MH 2 of 4. |
| F1 light/10–12,12b,13,15–23 | Playlists → Default → first Entry starts → mini pause → expanded paused → Sleep → return → Entries → player → mini → actions → close → History → Listening Timeline → Entries. “Play from here” becomes “Pause Episode” and returns. In 11/12/12b its top-left stays (786,558) / (2164,369) / (1803,527), sides 126 / 96 / 117 px, exactly 48 dp. Next control y848 / 541 / 796 holds too. Mini Play starts at (512,1967) / (1340,1414) / (1110,1926). Queue count after current changes from 2 to 3. Feed lengths can change on playback, e.g. 45 min to 37:20 with the common audio fixture. |
| F1 dark and large/10–15 | Directory or retained queue → actions including Move up → dismiss → transport → paused. At 13/14/15 the same row control stays at the light coordinates in dark and at (912,772) / (2302,453) / (1920,726) at 200%. Second title also stationary. Additional text consumes height and shifts controls between scales, never during the sampled toggle. |
| F2 light/30–38, dark and large/20–28 | Library → Deep Field → The quiet edge of the solar system → Add from detail → return → podcast → Add from row → dismiss → directory. Resume leads, four subordinate actions reflow into two pairs at 200%. Both sheets identify the Episode, preselect Default and explain “Already in this Playlist. Moving the Entry keeps your progress.” Play next and Play last clear system gestures even enlarged, bottom edges y2295 / 1504 / 2035. P dark/21 arrives without IME, 21a explicitly taps Search Episodes and raises it, 21b dismisses it. |
| F3 light/40–44,50–51, dark and large/30–33 | Under 30 minutes opens six matches, Inflation’s Add sheet in light, then return. Dark and large emulator sequences show the View and return, no matching Add interaction there. Settings opens and Back returns in light. On T/F directory and detail app bars share the same top below the system inset (48 / 136 px), with their own scrolling content. P portrait uses one level at a time below 136 px. |
| F4 player, dark and large/01–07 including 05a,b | Paused expansion → Sleep (Minutes 30, Start timer) → Back → Entries → Switch and play (Commute 3, Workshop 2) → dismiss → player → mini. This run does not start a timer or switch queues. P uses a list with transport, T can keep Entries, art and transport in three regions, F uses two at normal scale. Large text gives controls room by wrapping. P landscape clipping in the separate playing run is real, see finding 2. |
| F5 editing/00–07,10–15 | Settings → Listening stats actually opened on all three at 03, with Under 1 minute, 0 finished, 1 day and chart. Back retains the scrolled list. New View at 06 has a focused Name and draft reassurance. Library search 15 results → “quiet” → one match → detail → query retained → Views. Search field origin (42,346) / (1236,208) / (1093,331) through results. IME tops y1517 / 864 / 1372. |
| F6 editing/20–26 | New Playlist “Weekend” stays focused through rotation and restore on P/T, close to cover and reopen on F. At 24 the value is in [178,85,1602,326] / [320,208,1440,390] / [39,347,1041,570]. P goes full width in short landscape. Portrait/default Create bottoms 1496 / 848 / 1352 leave 21 / 16 / 20 px before IME. Reopen retains text. extra.log still shows 4974 / 5181 / 5200 after the kill request. This demonstrates background return only. |
| F7 probes/00–05 including F 01b,c | Podcast → long press one → Ctrl+A checks five → Back restores row commands. Quiet title y972→917 / 684→621 / 911→911 after scroll. No flat F scroll demonstrated. Half-open and reset retain the podcast. Tabletop scroll detailed below. |
| F8 probes/06–10 | Entries → “No History yet” with how to finish an Episode → Listening Timeline with Added Entry → Entries. The active tab indicator persists independently of keyboard focus. |
| F9 lifecycle/00–03 | Separate local “Outdoors” draft. lifecycle.log confirms 12177 → absent → 12404 / 12292 → absent → 12505 / 14500 → absent → 14734. Draft returns with the name intact, unfocused. Actual process recreation on each. |

### F10, keyboard and recovery

- **feedback/00–03.** Restored draft → “Default” → “Outdoors” → Enter. Red inline “There’s already a Playlist called “Default”.” and disabled Create give way to an enabled action. Name holds at the F5 field origin. Enter creates one Playlist, focus goes to Entries, “Created Playlist “Outdoors”” offers Undo. It is empty and can be made active. Default remains active.
- **04, 04b, 04c, 05.** Ctrl+Z moves Outdoors to Trash (1). P shows the directory. T/F retain a useful “Now in “Default”” summary, Open Playlist and Find Episodes beside it. At 04 and 04b Redo is on the snackbar. At 04c the snackbar has gone and “Redo: Restore Playlist “Outdoors”” appears in the toolbar at x691 / 688 / 634. No competing second Redo. New Playlist remains focused at x817 / 784 / 751 across the handoff. Ctrl+Shift+Z restores Outdoors, Trash 0, Entries focused, restoration message plus Undo.
- **06–08, 09, 10, 11, 11a, 12-dark-tab/next, 13-large-tab/next.** Contrast changes and reverses on actual pixels below, Entries stays focused through 08. History → Listening Timeline → Shift+Tab History → two Tabs to Find Episodes. Dark pair is Listening Timeline → Find Episodes. Enlarged pair is History → Listening Timeline. Focus ring and selection underline are distinguishable.
- **14, 16–17 and supplement/18–20.** The later Undo again focuses New Playlist. After the logged wait of about six seconds Redo is still in the snackbar. No toolbar tap established here and no 15. Settings help opens Keyboard shortcuts, including Ctrl+F/P/A/Z/Shift+Z. Separate 18 shows toolbar Redo at directory level (Settings remains adjacent on wide layouts). Tap actually restores Outdoors at 19. At 20 the settled toolbar offers to move it to Trash via Undo.

### Rotation, window, input and first use

| Strip | Observed outcome |
|---|---|
| behaviour/00–04,05–08 and matrix.log | P/T expand playing, rotate to 2400×1080 / 1600×2560 at rotation 1 then back to 0. Pause remains, elapsed 0:22 → 0:28 → 0:34. The rotated phone’s Episode caption loses ink. Deep Field survives the corresponding turns. Used the verified terminal orientation after rotation warnings. PNG and XML clocks can be a second apart. |
| F behaviour/02,03-0-book,03-1-tabletop,03-2-closed,03-3-flat and 06,07-0…07-3 | Playing at 0:24 → half-open book rot0 0:35 → half-open tabletop rot1 2152×2076 0:59 → closed rot0 1:10 → opened flat rot0 1:28. Pause and the current Episode persist. Book art ends x999, Position starts x1093 around x1038. Tabletop art ends y999, Position starts y1212 around y1038, Pause y1417–1573. Podcast stays Deep Field through the same sequence. |
| behaviour/09,10, T/F 11-hover,11-right | Two Tabs focus Back then Subscription settings on P, Views then Playlists on T/F. Hover lights the row and Play disk. No readable tooltip in the 550 ms PNG. Later XML cannot settle transient visibility. Secondary click opens contextual Play now, Add to a Playlist and Select Episode. |
| T probes/11-window-request,12-full | Actual freeform window [892,102,1668,1482], 776×1380 px or 388×690 dp. Queue in one pane with bottom destinations, clear of the caption. Full window restores rail, directory and Default. This is a real size change. |
| F probes/05a-tabletop,05b-tabletop-scrolled | Directory above fold with Select Subscriptions y937–985. Podcast region stays below, with title y1052 and Search action starting y1048. First title at y1239 scrolls away. “A telescope…” reaches y1663, Play y1850–1967. Useful scroll with the upper pane still present. |
| F probes/11,11a,11b,12,13–16 | Cover Default in normal light, dark and enlarged light, then Default in two panes on reopen. Cover Views → Search already containing “quiet” at 14. After typing, still one “quiet” and one result. Tests retained/selected text, not typing into a blank field. |
| probes/20,20a,20b,21–24 | Local guide with Hide and Add podcasts at normal and 200%. Hide at normal reveals “No Subscriptions yet” and Add podcasts. Empty Library → Add podcasts → Back at 23 closes keyboard, form still open → local Playlists. |
| P probes/20a1,a2,20c,e,f,g and fallback/14,15-direct-add,15-1-back,15-2-back | Guide action at 200% reaches Add podcasts and returns to guide. After Hide, enlarged direct Add also reaches Podcast name or feed address. Successive Back events close IME then return to Views without guide. Fresh repeat confirms IME visible then hidden. |

### Missing artwork, network and queue

**fallback/1-mini,1-expanded,2-mini,2-expanded.** No-cover server on 8766. First and second Entries show DF 1/4 with blue corner motif and MH 2/4 with rust diagonal in both player sizes. Letter pair, shape and queue position convey more than color. Accessible artwork names include the podcast, Episode and ordinal. This is independent of the regular server’s supplied initials WebPs.

**2a-before → 2b-error → 2c-recovered.** Server and fallback logs corroborate a 503 on sync/pull?since=26 and subsequent 200. “The server couldn’t sync. Showing local data” with Try again, then it clears. Local rows stay usable. First play control and shipping title keep the F1 origins throughout. No proof of a manual Retry tap or general sync reliability.

**3–13.** Ctrl+P twice shows expanded Pause then Play. Ctrl+F places focus in blank Library search. R gives “r” and 12 Episodes at 5a, Delete returns 15 at 6 without another tap. Insert “Who sets the price of rice?” with Play next, “Added 1 Entry to “Default”” plus Undo. At 9–10 Entries has five, rice third after the current shipping Episode. Switch and play at 11 actually reaches Commute, rice 1 of 3 with Pause at 12–13. Logs show no IME covering Entries or the switch. F 14–16 also collapses, reopens and reaches Entries again with keyboard absent.

### Settings and audio

- **Protocol 11** (input/seed/health.json, light/50 and editing/02–04). “Audio effects unavailable” explains the server update. Disabled effects say “Off · Server update required” even when the group explanation scrolls away. This is appropriate gating. Fixture.py serves a common silent MP3. Nothing here measures sound, real feed behavior or an upgrade.
- **settings/01–07 and settings.log** on fresh local data. 02a Volume boost, 02b Normalize volume and 02c Mono audio each have a distinct before/after pair. Switch checked false → true on each device, toggled back before the next. 03 reaches the stats row, 04 shows “No listening yet” and Find something to play. 05 returns, 06 dark and 07 enlarged are Settings.
- **audio/01–08 and audio.log.** Same local profile, scrolled list. 02 did reach Trim silence on all three, Off selected. No 03 selection evidence. 04 shows Settings again with Off, 05 empty stats, 06–08 Settings, including dark and enlarged. No inferred value change.
- **trim/01–06 and trim.log.** Fresh profile. Sheet title matches the row, “Shorten long pauses without changing speech speed.” repeats, Off selected above Gentle, Balanced, Aggressive. Selecting Gentle closes the sheet at 03 and reports the change. At 04 the control is away on all three, though the message can still name it. Ctrl+Z reveals Off at 05 with Redo, Ctrl+Shift+Z reveals Gentle at 06 with Undo.
- **reveal/01–12 and reveal.log.** Before each shortcut at 01 and 03 the Trim row is absent. 02 and 04 bring back the complete row, explanation and Off then Gentle at y304 / 176 / 292. Matched by row and value, excluding unrelated toolbar text. Below, N = Normalize volume, M = Mono audio. Two sequential inputs used one tree. No evidence of concurrency.

| Step | N | M | Observed result across P/T/F |
|---|---|---|---|
| 05-both | on | on | Both checked, Mono history last |
| 06-undo-mono | offscreen | off | Mono revealed at top, toolbar offers Undo Normalize, message offers Redo |
| 07-undo-normalize | off | off | Normalize revealed, next Undo is Trim |
| 08-redo-normalize | on | off | Next Redo is Mono |
| 09-redo-mono | offscreen | on | Mono revealed, Undo available |
| 10-swipe → 11-swipe-changed → 12-swipe-closed | — | — | Play selected → Star selected with sheet still open → Done returns to Swipe right, Star. Toolbar still says “Undo: Changed Mono audio to On”. No subsequent Undo input. |

### Legibility, access and implementation

Sampled solid foreground/background pixels at native resolution, converted sRGB to linear luminance and used (lighter + .05)/(darker + .05). Representative shared colors across P/T/F. Excluded antialiasing edges, decorative covers and disabled controls from threshold claims. Ordinary text threshold 4.5:1, meaningful non-text detail 3:1.

| Element and pair | Light | Dark or changed state |
|---|---|---|
| sim light,dark/11 queue title | #1B1B21 on #FAF8FF 16.27:1 | #E4E1E9 on #121318 14.35:1 |
| Same metadata | #46464F 8.86:1 | #C7C5D0 10.89:1 |
| sim/15 player track against surface | #777680 on #F4F3FC 4.07:1 | #918F9A on #1A1B23 5.39:1 |
| Player icon and caption on same surface | #2B50C8 6.18:1 | #B8C4FF 10.10:1 |
| feedback/06 → 07 → 08 Entries | #2B50C8 on #E5E7F9 5.55:1 | #002781 on #E1E3F2 10.25:1, returns to 5.55:1 |
| feedback/11a,12-dark-next Find Episodes focus outline | #171B2C on #CACDE4 10.87:1 | #DFE1F9 on #535669 5.61:1 |
| Other samples | Resume white on blue 6.81:1, duplicate error #BA1A1A 6.13:1 | Inverse Try again #B8C4FF on #303038 7.71:1 |

Getting started in probes/20-local-start has representative full lines of 47/46/45, 67/73/75 and 47/46/51 characters respectively. Body 14/21 sp, 150% leading. See MainActivity.kt:217–249 for theme and type. Controls reflow at 200%, including Episode date and duration on two intact lines in large/02. P behaviour/03 is a distinct narrow-action defect at normal scale.

**Node audit.** Counted occurrences, including repeats and disabled controls, of clickable, long-clickable, checkable, EditText and SeekBar candidates. Searched self and descendants for text or description. P 3,528 with 8 raw blanks, T 4,897 with 17, F 5,223 with 23. **All 48 blanks are clipped fragments, zero confirmed unnamed fully visible actions on each target.** Examples include an 18 px P settings/01 edge, 2 px T fallback/5a above the IME and 11 px F editing/10. APKsim clickable nodes 1,249 / 1,717 / 1,680, zero missing including descendants. These are screening counts, not unique actions or a TalkBack pass.

The Episode Button itself has “Episode · Nov 5 · 37:20”, Entries includes next count, transport names change with state. Position SeekBar has elapsed state in source, radio rows expose selection and switches checked state (EditorComponents.kt:196,260). SeekBar XML height about 44 dp despite PlayerPresentation.kt:539–541 requesting 48 dp, and the narrower drag affordance sits within a larger row. Exact effective touch regions need hit testing. No blanket minimum-size claim.

**Test reconciliation.** In each tests.txt, 9 tests, 2 failures at UiStabilityTest.kt:302, both regular and enlarged player cases matching bare “Episode”. Frozen source has that matcher. retest/assertion.diff and retest/UiStabilityTest.kt:294–303 replace the expected string with localized episode_with_duration using duration(1800.0). Same app, 9/9 per retest/<target>.txt. The assertions also inspect independently actionable player buttons, focusability, names on the clickable node and separate mini/row targets (351–387,422 onward). The test fixture’s 30:00 differs from captured demo metadata. These results resolve the assertion mismatch and cannot detect clipped glyphs.

checks/TEST-app.podlist.AdaptiveLayoutTest.xml reports 87 tests, no failures or skips. AdaptiveLayoutTest.kt:106–122,245–275,1219–1220,1573–1595,1647–1651 exercise gating, navigation placement, pane edges, restoration and player separation with simulated constraints. Useful support for design intent. Only recorded emulator transitions earn actual continuity credit.

**Risk trace.** SearchScreen.kt:29–45,83–87 keys rows to query, cancels/restarts evaluation on revision or submission, debounces changed typing 150 ms and delays progress 350 ms. A pending new query can temporarily leave an empty results region, while a same-query refresh can retain rows. Neither a visible flash nor a late overwrite is demonstrated. FormDraftState.kt:25–65 versions drafts. HistoryActions.kt:72–104 serializes and rechecks history. These defenses warrant a delayed-response test, not a timing score. EntryDragging.kt:94–211 contains translation, insertion feedback, autoscroll and stale handling. AppModel.kt around 312 records reorder history. Live drag feel and cancellation remain open.

## Cross-screen inventory

“None” means none observed in this state. Unless specified, body, labels and guidance are neutral on the content surface, primary actions use blue or its dark equivalent, disabled text is muted and the snackbar is inverse with a tinted action above the lower controls. “Top” means the relevant app bar, “footer” the visible pane or sheet footer.

| Screen | Success confirmation | Error | Waiting question | Undo | Empty state | Blocking notice | Main action | Examples or help |
|---|---|---|---|---|---|---|---|---|
| Welcome, Connect | Populated Views replaces form | None | Local or server, center | None | None | None | Start on this device, then Check and connect below URL | Server explanation and inline HTTPS example |
| Views, Library | Rule or subscription rows in place | None | None | Top history when available | No Subscriptions yet, Add podcasts in body | None | Top + and Search, guide Add inline | Getting started numbered card, Hide at top |
| Search, Add podcasts | Count above results | None | None | None | Blank search shows catalog | None | Search at head, Find podcasts beside input | Example podcast and feed URL under input |
| Podcast, View, Episode | In progress and position inline | None | None | Top when available | None | None | Play and Add trailing on results, filled Resume above detail commands | Show notes below commands |
| Add to a Playlist | “Added 1 Entry…” snackbar | None | Playlist choice in sheet | Snackbar Undo | New Playlist at list end | None | Play next and Play last footer | Duplicate and progress explanation by choice |
| Playlist directory, tabs | Active and count inline | Sync failure snackbar, Try again | None | Top named action after message | Empty Entries and Find Episodes, History explains how to populate | None | New Playlist top, Play trailing per row | Timeline records Added Entry |
| New Playlist, New View | Created Playlist snackbar and new detail | Duplicate red below Name, disabled Create | None | Snackbar then top | None | None | Create in footer by Discard | Draft guidance in View |
| Trash transition | Moved or Restored Playlist snackbar, count changes | None | None | Redo then top Restore, inverse on restore | Default preview on T/F if empty | None | Open Playlist and Find Episodes on wide preview | Name in snackbar |
| Mini, Now Playing, Entries | Play/Pause, elapsed and ordinal in place | None | Switch and play sheet names queues | History at top when available | None | None | Large central transport, inline in mini | Next count, date and duration |
| Sleep | None | None | Presets or Minutes in sheet | None | None | None | Start timer under Minutes | Start immediately label |
| Settings, audio | Changed or Restored plus value in snackbar | None | Trim sheet, single choice | Snackbar then top | None | Update server inline, unavailable effects muted | Switch in row, Trim closes on selection | Scope above rows, Trim explanation repeated |
| Settings, Swipe right | Star marked in sheet and row | None | Single choice sheet | Prior Mono action at top | None | None | Select, then Done in sheet | Command names only |
| Stats and help | Count and chart in body | None | None | Inherited top history | No listening yet, Find something to play | None | Find something to play below message | Getting started and Keyboard shortcuts in Settings |

**Mismatches.** Trim and Swipe both present single-select lists with Done. Trim closes and confirms, Swipe stays open, changes the row and leaves an unrelated Undo. These differ in commitment, feedback and reversibility. The last difference carries the major failure. Moving a still-visible Mono row to the top on reversal also disturbs context. Counted these in light stability. The transient-to-persistent Redo handoff on Playlist screens is consistent in time but far apart on T/F. Inline validation, inline capability notices and global network snackbars answer different questions. No inconsistent error color established. Main actions on like screens stay in their own regions.

## Checklist

Core only. Mac and web extras do not apply. Ratings cover observed tasks and corroborating source. A pass in a sampled sequence makes no claim about an unrecorded transition.

| Target | Pass | Fail | N/O | N/A | Coverage (pass + fail) / applicable |
|---|---:|---:|---:|---:|---:|
| Phone | 48 | 2 | 22 | 9 | 50/72 = 69.4% |
| Tablet | 49 | 1 | 22 | 9 | 50/72 = 69.4% |
| Foldable | 49 | 1 | 22 | 9 | 50/72 = 69.4% |

**Common passes (48)**

| IDs | Basis |
|---|---|
| FLOW-01, FLOW-02, FLOW-04, FLOW-05, FLOW-06, FLOW-07 | F1 controls and 503 recovery hold position. F5–6 typing and F10 focus survive. Feedback and sheet choices clear IME, paired pane tops and action rows align, empty tabs explain themselves and Create stays in the footer. Intentional reveal follows Undo. |
| KEY-04, KEY-08 | F10 rings, Tab and reverse sequence, Settings reference. |
| DLG-01, DLG-02, DLG-03, DLG-07, DLG-09 | Contextual notification rationale “Show download progress?” explains seeing and stopping downloads, Continue and Not now (IncomingContent.kt:32–45). Sheet Done with dismissal/Back. One anchored Episode menu. |
| CTRL-03, CTRL-04, CTRL-06, CTRL-07, CTRL-08 | Persistent Name and Minutes labels, bounded fields, duplicate feedback, grouped menu, scoped Search, Pause and import progress/Stop/Resume in SettingsScreen.kt around 108. |
| LIST-02, LIST-03, LIST-06 | Named lists and tabs, View sort in editor (ViewEditor.kt:190,255), selected directory, checked rows and radio choices. |
| DATA-01, DATA-05 | F6/F9 drafts and F10 recovery. Reversals that exist reveal the changed item, including offscreen Trim. Missing history separately below. |
| DRAG-01, DRAG-03 | Entry reorder implementation plus Move commands, accessible alternatives, history and OPML system file route. Source-supported, no completed emulator drag. |
| APPEAR-04, APPEAR-09, APPEAR-10 | Pixel pairs above, consistent icon family, tonal, outlined and filled controls. |
| TYPE-02, TYPE-05, TYPE-06, TYPE-07, TYPE-08 | Restrained weights, measured leading and line lengths, reflow, sentence case, typographic quotes. Initials and OPML are abbreviations. |
| COPY-01, COPY-02, COPY-03, COPY-04 | Specific placement verbs, recovery and duplicate text, empty Library and Stats, consistent product nouns. |
| AX-01, AX-02, AX-05 | Node audit, stateful selection marks, focus ring, time and playback state visible, pause accessible. App signals only, no claim about publisher transcripts. |
| START-02, START-03, START-04, START-05, START-06 | Dismissible guide remains available via Settings, local entry and scoped permission rationale at download. |
| WIN-03, SIDE-04, SET-01 | Resized windows retain essential controls, selected destination and wide context persist, app defaults separate from subscription overrides. |

**Failures and differences**

- **Major, P/T/F — DATA-04.** reveal/10–12 and AppModel.kt:430–441. A persisted swipe edit is skipped in the undo chain. Interaction & feedback ceiling 6.9.
- **Minor, P only — TYPE-03.** behaviour/03-rotated.png. The small secondary caption loses parts of two glyphs. **T and F pass TYPE-03** in their rotated and posture checks. Episode still reads, transport, elapsed and remaining time survive, and the full action name is accessible. No loss of an essential command or hierarchy under TYPE-05 or WIN-03. No major cap for this local defect.

**N/O on all three (22)** — APPEAR-03, APPEAR-05, APPEAR-11, AX-04, CTRL-05, DATA-06, DLG-04, DRAG-05, DRAG-06, EDIT-02, EDIT-05, FLOW-03, FOOT-02, KEY-01, KEY-06, KEY-07, LIST-07, PTR-03, PTR-04, RESP-01, RESP-02, START-01.

**N/A on all three (9)** — CTRL-02 (no checkbox hierarchy), LIST-01, LIST-04, LIST-05 (no tabular hierarchy, dense columns or disclosure tree), COPY-05 (no generation), START-07 (no account creation), TOOL-06, SIDE-03 (no user-hidden toolbar or sidebar), DLG-05 (no unexpected destructive default in scope).

### Android side by side

In the published gallery under `examples/screenshots/published/`, compared P light/41 and Trim against `android-phone/niagara/02-home-plum.jpg` and `android-phone/buzzkill/01-pick-action-top.jpg`. Niagara can afford a stronger single reading rhythm with one-line items. PodList needs the extra metadata line, but could give short options the consequence cues BuzzKill provides. T light/11 and 36 against `android-tablet/google-calendar/02-week-with-month-pane.jpg` and `android-tablet/solid-explorer/02-view-options-panel.png` show similar use of a larger working region and bounded choices with source context. Calendar gives roughly two thirds to the week. PodList’s large empty preview when undoing a Playlist is less purposeful. F light/32 against `android-foldable/google-calendar/01-month-with-event-detail.jpg` shows a comparable near-half split that keeps selection visible. PodList goes further in the recorded tabletop player. No imported desktop navigation, foreign modal convention or visibly hidden wide navigation. The compact four-across caption is a fit problem. The source gallery includes earlier Calendar captures (2024/2025), with unknown pixel densities. No same-release live Google podcast comparator. These references establish visual relationships only.

### Android signals

S = rendered image, R = recorded emulator behavior and XML, C = frozen source. Each entry covers the named target independently. “—” is outside that target’s signal set. Verdicts cover demonstrated portions only.

| Signal | P | T | F | Evidence and limits |
|---|---|---|---|---|
| L1 Navigation | Native | Native | Native | S/R light/10,11,31,41. Three equal destinations, top titles and Up, root actions kept separate. Compact bottom bar, rail with space. |
| L2 Visual language | Adapted | Adapted | Adapted | S/C sim/11,15,32,36 in both themes. Material hierarchy, custom artwork transport, related icon weights and intentional blue. |
| L3 Density, text, frame | Adapted | Native | Native | S/R/C 48 dp row buttons, 14 sp body, IME and gesture clearance, large/02,22,23. P narrow caption loses ink. Slider hit extent unresolved on all. |
| B1 System navigation | Native | Native | Native | R/C F2/F4, probes/23, P double Back and AdaptiveFrame.kt:181–192. IME, sheet and task history unwind in order. Predictive preview animation N/O. |
| B2 Preferences and access | Adapted | Adapted | Adapted | S/R/C dark, large, feedback/06–08, named controls and checked switches. Custom palette tracks system changes. Live speech, non-English layouts and high contrast in dark N/O. |
| B3 System surfaces, lifecycle | Native | Native | Native | R/C F9 confirmed restart, optional server, contextual download notification rationale. Full permission, system media and share journeys not exercised. |
| L4 Uses window | — | Native | Native | S/R light/11,32, player/05, editing/10. T 80 dp rail, bounded reading/field column and three-region player. F 80 dp rail and narrower paired content. Both collapse with width. |
| B4 Input parity | — | Adapted | Adapted | R F7/F10, behaviour/11 pair, fallback/3–6. Hover feedback, secondary menu, focus and shortcuts. No proof of complete keyboard paths, tooltip timing or input attachment. |
| B5 Windowing and transfer | — | Native | Adapted | R/C T probes/11–12 actual captioned freeform. F editing/24–25 and probes/11–12 real width changes, adaptive layout source. F desktop caption and cross-app transfer on both N/O. |
| B6 Connected displays | — | N/O | N/O | No external-display move. |
| L5 Fold-aware layout | — | — | Native | S/R F behaviour/03-0,03-1, probes/05a,b. Independent regions clear measured fold axes. |
| B7 Fold continuity | — | — | Native | R F behaviour/02–03-3 and 06–07-3, F6. Progress advances, podcast and focused draft persist. Deep scroll through all poses untested. |
| B8 Cover and inner | — | — | Native | S/R F probes/11–16. Actual cover switches to one pane, supports dark, large and retained search, restores inner context. |

No demonstrated Foreign pattern. Physical posture comfort, live TalkBack or switch access, effective touch edges, hover dwell (ActionTooltip in EditorComponents.kt around 370), full keyboard traversal, reduced motion, dark high contrast, relaunch of deep scroll, transfer, slow work and concurrent history remain open. No release footprint, physical performance, end-to-end network or audio conclusions.

## Scores

Strong = 7.0–8.9, Competent = 5.0–6.9, Exemplary = 9.0–10.0. Each score uses its category anchor. All are Strong except where marked. Stability is limited to measured transitions, with light default / dark default / light 200% in that order. Dark and enlarged strips cover fewer secondary interactions. The lowest stability band caps Consistency & polish at 8.9 on each. No scored FLOW failure. DATA-04 alone imposes a major ceiling, 6.9 on Interaction & feedback. No blocker, no cap on Platform fit or other categories. The minimum 6.9 limits each holistic Overall to 8.9. The cap changes Interaction on all three. Overall reflects the cost to repeated use, without averaging the rows.

### Android phone

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 7.5 | Queue titles wrap cleanly above smaller metadata and the guide has comfortable leading. Landscape’s damaged date and duration pull an otherwise precise small scale down. | accessibility |
| Hierarchy | 8.3 | light/32 Resume clearly dominates the four actions. In mini, recognizing the Episode from art and a number still costs a lookup. | hierarchy |
| Spacing & density | 7.8 | light/11 leaves independent tap space and a steady mini bar. At 200% the list loses scan depth, while the short landscape panel squeezes four tiles. | content-first |
| Color & contrast | 8.6 | Queue metadata stays above 8:1, high contrast materially strengthens focus. Frequent blue secondary actions compete slightly with selected navigation. | color-restraint |
| Iconography | 8.1 | Play, skip and list marks read at small size, and fallback art varies by shape. Episode’s document glyph needs its caption to distinguish it from Entries. | conventions |
| Consistency & polish | 7.6 | Stability **7.7 / 8.4 / 8.1**. F1 rows and F5 input hold, F10 maintains focus. Settings closure and reveal differ, and the landscape crop is conspicuous. | stability, craft |
| Clarity | 7.9 | Guide teaches Views, and duplicate placement explicitly preserves progress. Trim levels lack a concrete consequence and artwork alone cannot identify every item. | plain-language |
| Platform fit | 8.2 | Looks 8.0, Behaves 8.3 → 8.2. Native navigation and IME-first Back, confirmed draft recovery. Narrow caption and inconsistent sheet closure hold it below reference quality. | conventions |
| Interaction & feedback | 6.9 | Competent ceiling, DATA-04. Enter, selection, two-step Back and durable Playlist reversal are strong. A gesture preference can silently leave Undo pointing at audio. | forgiveness |
| **Overall** | **7.9** | The player and library work well in short visits. Loss of detail on a turn and unreliable reversal of the last preference matter across repeated use. Below 8.9 ceiling. | character, user-control |

### Android tablet

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.5 | Bounded fields, legible 67–75 character guide lines and clean enlarged duration wrap. Several similarly weighted lines of Settings help slow scanning. | craft |
| Hierarchy | 8.4 | light/11 preserves queue context and player/05 makes room for three distinct jobs. feedback/04b spreads a small recovery task over two distant regions. | hierarchy |
| Spacing & density | 8.6 | Rail, capped detail, centered entry form and compact freeform layout all serve the window. Sparse Default preview makes relatively little use of the right pane. | adaptability |
| Color & contrast | 8.5 | Inverse feedback and a high-contrast focus outline are strong across the wide field. Numerous equal blue commands in separate panes dilute priority slightly. | color-restraint |
| Iconography | 8.3 | Paired rail symbols, queue controls and player tiles retain a common weight. The bare history arrow at the far side relies on context for its object. | discoverable-commands |
| Consistency & polish | 8.0 | Stability **7.8 / 8.5 / 8.3**. T freeform preserves selected queue and focused controls keep their bounds. Distant handoff, unnecessary re-anchoring and unlike choice sheets cost polish. | stability |
| Clarity | 8.1 | Persistent selection, counts and named placement make the directory useful. “Now in” plus Open Playlist requires distinguishing preview from actual detail. | plain-language |
| Platform fit | 8.6 | Looks 8.8, Behaves 8.5 → 8.6. Genuine 388 dp window adaptation and pointer menu complement rail and panes. Hover help and the split history surface leave room to refine input parity. | conventions, adaptability |
| Interaction & feedback | 6.9 | Competent ceiling, DATA-04. Keyboard creation, right-click, restore and ordered audio history all work. Latest swipe change lacks reversal and the persistent rescue action is far away. | forgiveness |
| **Overall** | **8.2** | Efficient queue work and real resizing carry the experience. Split feedback and one missing history step make recovery less dependable than browsing. Below 8.9 ceiling. | content-first, feedback |

### Android foldable

| Category | Score | Evidence and anchor | Principle |
|---|---:|---|---|
| Typography | 8.3 | F behaviour/03-0…3 keeps date and duration readable from book to cover. Tabletop breaks before duration, and narrow paired Settings text needs more lines. | accessibility |
| Hierarchy | 8.6 | F player and podcast dedicate a region to each job across the hinge. Cover mini still asks the listener to recognize art or inspect Episode. | hierarchy |
| Spacing & density | 8.5 | Useful dual panes at 852 dp and single task at 443 dp. Tabletop’s separate scroll works, though little podcast depth survives below the fixed heading and Search. | adaptability |
| Color & contrast | 8.5 | Dark cover retains queue contrast, distinct artwork motifs and readable action boundaries. Tile and destination emphases can compete in the narrower inner panes. | color-restraint |
| Iconography | 8.2 | Same destination family on rail and bar, labeled transport and clear state symbols. Document and list glyphs alone still give little Episode identity. | conventions |
| Consistency & polish | 8.1 | Stability **7.9 / 8.4 / 8.2**. F6 draft and F7 podcast survive reconfiguration, cover search retains its query. Revealing Mono removes useful neighbors and choice confirmation varies. | stability |
| Clarity | 8.0 | Counts and preserved selection explain the transition to the cover. Trim intensities and similar covers still require recognition or another step. | plain-language |
| Platform fit | 8.7 | Looks 8.9, Behaves 8.6 → 8.7. Measured axis clearance, separate scroll, advancing clock and live draft across poses are unusually convincing. Short lower-pane capacity and sheet behavior limit the grade. | adaptability, conventions |
| Interaction & feedback | 6.9 | Competent ceiling, DATA-04. Media continuity, checked selection, restoration and keyboard entry work through substantial change. Swipe history still skips the latest assignment. | forgiveness |
| **Overall** | **8.3** | The fold materially improves listening alongside browsing and preserves continuity on the cover. The Settings reversal gap and short tabletop working area keep it under the 8.9 ceiling. | character, adaptability |

## Next step

Ranked by consequence. The first two are defects. The rest are design opportunities with observed tradeoffs. No changes to the app or capture set.

1. **Major · P/T/F · Settings → Swipe right · DATA-04, forgiveness.** In `reveal/<target>/10-swipe.png`, `11-swipe-changed.png`, `12-swipe-closed.png` and XML, one persisted Play → Star change produces zero new Undo entries on three of three profiles. The available command names Mono audio. An Undo now risks changing sound unexpectedly. No post-Done shortcut was sent. SettingsScreen.kt:174–177 invokes AppModel.kt:430–441, which serializes and saves the choice without recording a reverse step. Compare appearance at 414–423 and audio around 238–278. Capture the old value for that direction under the lock, record the inverse after a successful change, reveal the affected row and report the new value. Ignore no-ops and failed writes. Check setResumeContext at 321 for the same source risk separately. **Highest priority on every target.** Side by side, Star should offer Undo Swipe right, then Play and Redo. A second Undo should reach Mono. Two Redos should restore Mono then Star with the correct rows visible.
2. **Minor · P · landscape Now Playing · TYPE-03, craft.** Compare `phone/behaviour/02-expanded.png`, `03-rotated.png`, `04-restored.png`. The Episode action occupies [1886,737,2122,949], 236×212 px or about 90×81 dp. In the rotated crop the lower left stroke of N and much of the final 0 disappear along the rounded boundary of “Nov 5 · 37:20”. Tree text is complete. T rotated, F book, tabletop, cover, flat and all large/02 comparisons retain the glyphs. PlayerPresentation.kt:383–401 allows four equal compact actions. Selection.kt:94–105 gives a weighted text button 4 dp horizontal padding inside the rounded ButtonControls.kt shape. **Highest-impact phone layout change.** Use two columns when the measured caption will cross the safe inset, or use a less rounded tile with sufficient inset. Keep full type and the accessible name. Compare the same crop and a longer localized date, with both end glyphs intact, transport reachable and no new visible names.
3. **Minor opportunity · P/T/F · Settings history reveal · stability, DATA-05 passes.** In `reveal/<target>/05-both.png` → `06-undo-mono.png` the already visible Mono row goes from y1073→304 / 726→176 / 1008→292, shifting about 293 / 275 / 294 dp. Normalize leaves view. SettingsRows.kt:34–44 calls animateScrollToItem on each new reveal token. Only scroll when the whole row, including help, is obscured. Retain double-Undo support. **Highest-impact Fold refinement.** Compare both switches remaining visible on inner display, especially in a shallow pane, against offscreen Trim still being revealed. Recheck on cover and tabletop, where this specific Undo sequence was not run.
4. **Minor opportunity · T and F · Playlist recovery · discoverable-commands.** `tablet/feedback/04b-undo-settled.png` → `04c-after-snackbar.png` moves Redo text from x1878 y1455 to an icon at x688 y64. F moves from x1767 y1975 to x634 y155. The detail snackbar hands responsibility to the directory toolbar. The action survives, and focus is stable. **Highest-impact tablet layout change.** Keep one persistent history location near the affected pane, with a visible Restore Outdoors label when there is room. Compare after timeout with Default’s preview still usable and the recovery target discoverable without crossing the window. Avoid a second competing Redo.
5. **Minor opportunity · P/T/F · single-choice sheets · conventions and plain-language.** `trim/<target>/02-trim.png` → `03-selected.png` closes on one tap. `reveal/<target>/10–12` takes selection then Done. AudioSettingsEditor.kt:31–49 clears sheet state on save while SettingsScreen.kt leaves the Swipe picker open. Choose one immediate-apply convention, with the same confirmation and dismissal behavior, and explain the three non-Off strengths in terms of how much pause remains using verified engine behavior. Compare matched sheets for predictable tap count, Back semantics and an informed choice without playing trial audio.

**Verification still needed.** Exercise a delayed search while typing and during a revision, a failed settings write, Undo after Star, actual minimum hit edges, live TalkBack through both player sizes, full keyboard and drag paths, high contrast in dark and long localized dates. Measure input and frame times on physical hardware including hinge transitions. These are recommendations only. No implementation iteration or drift assessment.
