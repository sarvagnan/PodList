# PodList for Android, round 20 · independent audit (Fable)

Reviewer: Fable. Date: 14 December 2026. Method: full audit in `~/Documents/UI_Guidelines/CRITIQUE.md` at `05ce726` (verified). Evidence: `podlist-grading/android-20/`, frozen. All three manifest hashes match the brief (`shasum -a 256` of each profile's `SHA256SUMS`), and the pair counts are 133, 135 and 141.

Evidence paths below are relative to `podlist-grading/android-20/`.

## Calibration

Scored before opening any PodList capture.

| Image | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `things/02-project-headings.png` | 9.2 | 9.3 | 9.1 | 8.2 | 8.6 | 8.8 | 8.8 |
| `bbedit/30-settings-menus-and-shortcuts.png` | 7.8 | 7.6 | 8.2 | 7.8 | 6.6 | 7.4 | 8.0 |

- **Things 02** loses points for faint note glyphs and trial badge, a bottom row clipped under the toolbar, and unlabelled bottom glyphs.
- **BBEdit 30** loses points for truncated labels ("FTP/SFTP Bro…", "Preview Wind…"), a clipped top sidebar item, sidebar illustrations of mixed detail, and pale "click to set" text.

## Results at a glance

| Target | Overall | Platform fit | Coverage | Lowest category | Caps applied |
| --- | ---: | ---: | ---: | --- | --- |
| Phone (Pixel 7, 411 × 914 dp) | **7.3** | **6.9** (8.1 before cap) | 65% | Platform fit 6.9 | WIN-03 and EDIT-02 cap Platform fit at 6.9 |
| Tablet (Pixel Tablet, 1280 × 800 dp) | **6.7** | **6.9** (7.3 before cap) | 66% | Spacing & density 6.2 | CTRL-04 caps Consistency & polish at 6.9; SIDE-04 and EDIT-02 cap Platform fit at 6.9 |
| Foldable (Pixel 9 Pro Fold, inner 852 × 883 dp, cover 443 × 994 dp) | **7.1** | **6.9** (7.8 before cap) | 66% | Platform fit 6.9 | SIDE-04 and EDIT-02 cap Platform fit at 6.9 |

No blocker failed on any target. Every major failure is listed under [Ranked findings](#ranked-findings).

## Frame

- **Task.** Find Episodes through Views or Library, build Playlists, control playback. Runs on one device or against a private server.
- **Targets.** Android phone, tablet and book-style foldable, each graded on its own windows.
- **Era.** Android 16 (API 36) emulators, Google APIs x86_64, SwiftShader, English. Debug APK 0.1.0, SHA-256 `75ed0a47…5d30da0`, compile SDK 37.2, target 37, minimum 34, Compose BOM 2026.09.00, Material 3 1.4.0 (plain Material 3; Expressive is not used and is not required).
- **Posture.** A calm personal media tool, touch first, with keyboard and pointer expected on the larger windows.
- **Audience.** Podcast listeners who curate queues.
- **Nearest exemplars.** Niagara and BuzzKill for phone restraint; Solid Explorer and Google Calendar for tablet and foldable list-detail (`examples/grades/platform-fit/android.md`). Gallery techniques used for comparison: a supporting pane beside the main view, bounded panels, and marking what the detail pane shows.
- **Character.** Text-first lists on neutral surfaces, one blue for actions, artwork as the only other colour.
- **Owner decisions respected.** Three destinations, View terminology, PodList blue `#2b50c8`, and artwork-led players with no visible podcast or Episode name. I score their effects and propose only within them.

### What I inspected, and how

- **Screenshots.** All 133 phone captures, 74 of 135 tablet captures and 66 of 141 foldable captures, on contact sheets, with full-resolution crops where a finding depended on detail. The tablet and foldable captures I did not open are repeats of screens I did open (return steps and second appearances); their UI Automator trees were still compared by script.
- **Trees.** Same-screen pairs compared from the XML with a 2 dp tolerance: 21 pairs on phone, 21 on tablet, 22 on foldable. `controls.csv`, `ledger.csv` and `flows.csv` read for all three.
- **Logs.** `matrix.log`, `extra.log`, `probes.log`, `lifecycle.log`, `tests.txt`, `run-info.txt` for each profile, and `repeat.log` on phone.
- **Tests.** Assertions read in `UiStabilityTest`, `SheetFeedbackTest`, `AdaptiveLayoutTest` and `EpisodeSwipeGestureTest`. Device runs: `OK (5 tests)` on each profile. Unit results in `checks/`: 65 tests, no failures.
- **Source.** `apps/android/app/src/main` for causes and for semantics that a tree dump can't show.

Evidence codes: **(S)** screenshot, **(R)** emulator run with tree or log, **(T)** assertion in a test that ran, **(D)** source or design document only.

## Flows

| Flow | What ran | Folders |
| --- | --- | --- |
| F1 | Start playback from a Playlist, Entry menu, transport | `light`, `dark`, `large` |
| F2 | Library → podcast → Episode → menu → Add sheet → back | `light`, `dark`, `large` |
| F3 | View → Add sheet → back | `light`, `dark`, `large` |
| F4 | Now Playing, Sleep, Entries, back to the mini player | `player`, `dark`, `large` |
| F5 | Search, query, result, detail, back | `editing` |
| F6 | New Playlist draft across rotation or fold, then Home and reopen | `editing` |
| F7 | Long press to select, Ctrl+A, Back | `repeat` (phone), `probes` |
| F8 | Playlist tabs: Entries, History, Listening Timeline | `repeat` (phone), `probes` |
| F9 | Draft "Outdoors", Home, process kill, reopen | `lifecycle` |

- **Widths.** Phone 411 dp (compact) and 914 × 411 dp landscape. Tablet 1280 dp (expanded), 800 dp portrait (medium) and a 388 × 690 dp freeform window (compact). Foldable 852 dp inner (expanded), half-open in both orientations, and the 443 dp cover (compact).
- **Appearances.** Light, Dark, and Light at 200% font scale.
- **Timed runs.** None. RESP-01, RESP-02 and FOOT-02 are N/O.
- **Scripts.** `input/{connect,tour,matrix,extras,probes,cap,lifecycle,repeat}.py`. Measurements: each profile's `flows.csv`, plus my same-screen comparisons of the XML bounds.

### Measurements

**Stability (FLOW-01).** No same-screen pair moved a core element by more than 2 dp on any target, in any appearance. Pairs include returns from menus, sheets, Now Playing, Search detail, selection, Playlist tabs, rotation, fold and unfold, freeform resize and process death.

- Phone: `light/00→44→51`, `31→35→37`, `32→34`, `41→43`; `player/02→04→06`, `01→07`; `behaviour/02→04`, `06→08`; `editing/23→25→26`; `repeat/02→05`, `08→11`; `lifecycle/02→03`; `dark/13→14→15`. All 0 moved.
- Tablet: the same set plus `probes/07→10→12-full` (freeform and back). All 0 moved.
- Foldable: the same set plus `probes/01→01c-reset`, `probes/10→12-opened`, `editing/23→25→26` (closed and reopened). All 0 moved. `probes/01→01b-half-open` moves the detail pane 14.4 dp so the pane boundary lands on the fold, and `01c-reset` returns it exactly.

Two moves are caused by the person, so they pass FLOW-01 but are polish findings:

- Pressing **Play from here** relocates the Cursor label and reflows two rows: 10.3 to 20.6 dp on phone and foldable, 3 to 16.5 dp on tablet (`light/11-f1-02-queue → 12-f1-03-playing`).
- On tablet and foldable, entering selection or the View editor removes the navigation rail and slides both panes 80 dp left (`probes/01-f7-01-podcast → 02-f7-02-selected`, `editing/05-return → 06-new-view`). Back restores every position exactly.

**Drafts and focus (FLOW-02, DATA-01).** "Weekend" and field focus survive rotation, fold and Home/reopen (`editing/23→25→26`). "Outdoors" and focus survive process death on all three: the logs show the process ID before Home, `none` after the kill, and a new ID after reopening (phone 10950 → 11164, tablet 12196 → 12446, foldable 13534 → 13744). In `extra.log` the earlier "after kill" line still shows a live process, so `editing/26` is a reopen, not a kill; I credit process death only from `lifecycle`.

**Contrast (APPEAR-04).** Every genuine text pair passes.

| Pair | Ratio |
| --- | ---: |
| Body `#1B1B21` on `#FAF8FF` | 16.3:1 |
| Secondary `#46464F` on `#FAF8FF` | 8.9:1 |
| Accent text `#2B50C8` on `#FAF8FF` | 6.5:1 |
| Dark body `#E4E1E9` on `#121318` | 14.4:1 |
| Dark secondary `#C7C5D0` on `#121318` | 10.9:1 |

Every ledger row below 4.5:1 is an artefact: a label under the keyboard, a disabled button, or a node clipped to a sliver. Pixel samples of state fills are low: directory selection `#DFE1F9` on `#FAF8FF` is 1.23:1 (about 2.0:1 in Dark), and the keyboard focus layer `#E4E2E8` is 1.22:1. These are stock Material 3 state layers, not text, so APPEAR-04 passes; they are findings 9 and 10.

**Targets.** Every actionable node is at least 48 × 48 dp except the stock seek slider at 44 dp tall. Other entries under 48 dp in `controls.csv` are rows clipped by scrolling or by the keyboard. `UiStabilityTest` asserts 48 dp, a Button role, a name and independent focus for Episode-row, Entry-row and mini-player controls at 1× and 2× text (T).

**Names (AX-01).** No actionable node lacks a name. Clickable rows with empty labels merge their children's text. The slider carries "Position" and a time state in source. One exception needs a look: on the foldable, `editing/10-f5-01-search` has a focusable, clickable, unnamed 387 × 48 dp row node that draws as a blank band above the keyboard.

## Cross-screen inventory

No capture in any profile shows a success confirmation, an error, a waiting question, an Undo or a blocking notice. Those columns are N/O from the frozen set. `SheetFeedbackTest` (T) shows only that a snackbar with Undo stays above a sheet's Done and clear of its options.

| Screen | Empty state | Main action | Examples or help |
| --- | --- | --- | --- |
| Views root | Getting started card: three steps, tonal **Add podcasts**, **Hide** (`probes/20-local-start`) | New View, top bar trailing | The card |
| Library root | "No Subscriptions yet. Subscribe to podcasts to fill Views with their Episodes." with tonal **Add podcasts**, top leading (`probes/21-empty-library`) | Add podcasts, top bar trailing | None |
| Playlist | History: "No History yet. Finish an Episode from Entries to build it." with tonal **Show Entries** | Play from here, on each row | Timeline hint above the list |
| Podcast page | None captured | Play Now, on each row | None |
| Episode | None | Filled **Play Now**, full width under the header; **Resume** trailing in the Playlist row | None |
| Now Playing | None | Play or Pause, centre | None |
| Sleep sheet | None | Filled **Start timer**, bottom trailing | None |
| Add sheet | None | Tonal **Play Next** and **Play Last**, bottom trailing | None |
| Search | Result count | **Save as a View**, text button under the field | None |
| New Playlist | None | **Discard draft** and filled **Create Playlist**, trailing, directly under the field | None |
| New View | None | "15 Episodes match", **Discard draft**, filled **Create View** in a footer pinned above the keyboard | "Your conditions are kept until you create the View." |
| Connect to a server | None | Filled **Check and connect**, trailing under the field | Example under the field, explanation below the action |
| Add podcasts | None | Search key | Import paragraph above the field, example under it |
| Detail pane at root (tablet, foldable) | "Choose a View to see its Episodes" and two siblings, centred, no action | None | None |

**Mismatches.**

1. The two create forms place their actions differently: inline under the field (New Playlist) and in a pinned footer (New View). On tablet and foldable New View also hides the rail and New Playlist keeps it.
2. Help sits above the field on Add podcasts, below the action on Connect to a server, and under the section heading in New View.
3. "Now playing" on the Cursor label, "Now Playing" on the screen title and the mini player's name.
4. Subscriptions are selected through a visible row, **Select Subscriptions**. Episodes are selected only by long press.
5. On tablet and foldable the directory marks the open podcast, then drops the mark when one of its Episodes opens.
6. The Sleep sheet repeats its title as its first label.

Empty states are consistent: one sentence, one tonal action, same position.

## Checklist

All 81 core IDs have a verdict. Phone is the full list; tablet and foldable differences follow.

### Phone

Coverage **65%** (pass 45 · fail 4 · N/O 26 · N/A 6).

**Failures.**

| ID | Severity | Evidence |
| --- | --- | --- |
| WIN-03 | major | Landscape, 914 × 411 dp. `editing/24-f6-03-rotated`: the focused Name field is behind the keyboard and absent from the tree. `behaviour/07-rotated`: no Episode row is visible, the title wraps as "Librar / y", and Search Episodes is clipped to 11 dp. |
| EDIT-02 | major | `repeat/04-f7-03-ctrl-a`: Ctrl+A leaves "1 selected". The handler exists (`Selection.kt:68`) but did not act in the tested state. A hardware keyboard is secondary on a phone; the verdict follows the observed result. |
| START-03 | minor | `probes/22-add-podcasts`: a five-line paragraph about file imports sits above a search field on a page with no file control. |
| COPY-04 | minor | "Now playing" and "Now Playing"; "Play Now", "Play Next", "Mark Played" beside "Start timer", "Discard draft", "Show notes". |

**Passes, grouped.**

| Group | IDs | Basis |
| --- | --- | --- |
| Flow stability | FLOW-01, -02, -04, -05, -06, -07 | Measurements above (R); Undo above Done (T) |
| Keyboard | KEY-04 | New input tasks focus their field; Tab shows a focus layer and a tooltip (`behaviour/09-tab`, `10-second-tab`). Weak indicator, finding 9 |
| Dialogs | DLG-01, -07, -09 | No alert in any flow; sheets pair their actions; menus open from their trigger |
| Controls | CTRL-03, -04, -05, -06, -07 | Floating labels persist; widths fit a phone; menus hold related commands; search names its scope |
| Lists | LIST-02, -06, -07 | Contextual headings; selected destination and chosen radio marked; tap opens |
| Data | DATA-01, -06 | Drafts and the open screen survive process death (R) |
| Drag | DRAG-01 | Move up and Move down in the Entry menu, plus custom accessibility actions (D). The drag itself was not run |
| Pointer | PTR-04 | Tooltips on focus (R) and tested as long-press actions (T) |
| Appearance | APPEAR-03, -04, -09, -10 | Light and Dark both usable; contrast table above. Android's contrast setting was not exercised |
| Type | TYPE-02, -03, -05, -06, -07, -08 | 12 sp minimum; 200% reflows without clipping; curly quotes, minus sign, multiplication sign |
| Copy | COPY-01, -03 | Specific verbs; empty states give a next step |
| Accessibility | AX-01, -02, -04, -05 | Names and roles in every tree and in tests (R, T); status in words; non-gesture alternatives for swipe, drag and long press (D) |
| Start | START-01, -02, -04, -06 | Usable first screen; Getting started can be hidden; no prompt at launch; no account needed |
| Structure | TOOL-06, SIDE-03, SET-01 | Hidden chrome returns on Back; one Settings place |

**N/O.** FLOW-03, KEY-01, KEY-06, KEY-07, KEY-08, DLG-02, DLG-03, DLG-04, DLG-05, CTRL-08, LIST-03, LIST-05, DATA-04, DATA-05, DRAG-03, DRAG-05, DRAG-06, PTR-03, APPEAR-05, APPEAR-11, COPY-02, START-05, EDIT-05, RESP-01, RESP-02, FOOT-02.

Two of these are blockers that the evidence can't settle: KEY-01 (only two Tab presses were run) and DRAG-03 (no drop was performed).

**N/A.** CTRL-02 (no checkbox hierarchy), LIST-01 and LIST-04 (no columnar data), COPY-05 (no generated content), START-07 (no account creation), SIDE-04 (single pane in the phone's primary window).

### Tablet differences

Coverage **66%** (pass 43 · fail 7 · N/O 26 · N/A 5).

| ID | Phone | Tablet | Evidence |
| --- | --- | --- | --- |
| WIN-03 | fail | **pass** | Landscape, portrait and a 388 × 690 dp freeform window all adapt (`probes/11-window-request`, bounds confirmed in `probes.log`) |
| SIDE-04 | N/A | **fail, major** | `light/31-f2-02-podcast` marks Deep Field; `light/32-f2-03-episode` drops the mark. Same in `dark/22` and `behaviour/11-right` |
| CTRL-04 | pass | **fail, major** | Name field 732 dp wide (`editing/22-f6-01-new`); Search Episodes the same width; both stretch with the pane. The design caps forms at 560 dp |
| CTRL-05 | pass | **fail, minor** | **Play Now** is a 732 dp filled bar (`light/32-f2-03-episode`) |
| TYPE-06 | pass | **fail, minor** | About 116 characters a line in the Add podcasts paragraph (`probes/22-add-podcasts`, 732 dp at 12 sp) |
| EDIT-02 | fail | fail, major | `probes/03-f7-03-ctrl-a` |
| START-03, COPY-04 | fail | fail, minor | Same strings |

### Foldable differences

Coverage **66%** (pass 46 · fail 4 · N/O 26 · N/A 5).

| ID | Phone | Foldable | Evidence |
| --- | --- | --- | --- |
| WIN-03 | fail | **pass** | Flat, book, tabletop and cover each get a fitting layout |
| SIDE-04 | N/A | **fail, major** | `light/32-f2-03-episode`, `behaviour/11-right` |
| CTRL-04, CTRL-05, TYPE-06 | pass | pass | The detail pane is about 387 dp, so fields and lines stay phone-sized. The Sleep field is 608 dp inside a 640 dp sheet; I pass it because the sheet is bounded |
| EDIT-02 | fail | fail, major | `probes/03-f7-03-ctrl-a` |
| START-03, COPY-04 | fail | fail, minor | Same strings |

### Android signals

**Phone**

| # | Verdict | Evidence |
| --- | --- | --- |
| L1 Navigation | Native (S, R) | Bottom bar with three equal destinations, outlined and filled icon pairs; top bars with a title, Up only on inner screens, actions trailing |
| L2 Visual language | Native (S) | Consistent Material 3 from one seed; one symbol family |
| L3 Density, text, frame | Native, with one tell (S, R) | dp and sp sizing, 48 dp targets, 12 sp minimum, 200% without clipping, edge to edge. Tell: in landscape the focused field sits under the keyboard |
| B1 System navigation | Native (R, D) | Back returns through each task's history in every flow. Predictive Back is opted in and handled in source; the gesture animation is N/O |
| B2 Preferences and access | Native (R, T, D) | Named and typed nodes; text scales; System default, Light and Dark. Live TalkBack and language are N/O |
| B3 System surfaces and lifecycle | Native (R, D) | Draft restored after process death (R). Sharesheet through `Intent.createChooser`, a notification channel, permission asked at first download with a reason, three app shortcuts, a media session (all D) |

**Tablet** (phone signals hold, except L3)

| # | Verdict | Evidence |
| --- | --- | --- |
| L3 | Adapted, with a Foreign tell (S, R) | Mini-player controls sit in the gesture area: Play ends 13 dp above the screen edge and the gesture handle is drawn across it (`light/00-start`, Play at `[1312,1478][1408,1574]` of 1600 px) |
| L4 Uses the window | Adapted, with Foreign tells (S, R) | Rail, list-detail, root placeholders, 640 dp sheets, 560 dp setup forms. Tells: 732 dp text fields and button, a 1168 dp mini player with five controls 280 dp apart, Entries rows about 1170 dp wide inside Now Playing |
| B4 Input parity | Adapted, with a Foreign tell (R) | Hover state shown (`behaviour/11-hover`). Tab focus visible but faint. Secondary click opens the Episode instead of a menu (`behaviour/11-right`). Ctrl+A had no effect |
| B5 Windowing and transfer | Native (R) | Freeform at 388 × 690 dp switches to the bar and one pane and keeps the Playlist; returning to full screen restores every position; rotation keeps the draft; no orientation lock. Split-screen, caption bar and drag between apps are N/O |
| B6 Connected displays | N/O | Not run |

**Foldable** (phone and tablet signals hold, with these readings)

| # | Verdict | Evidence |
| --- | --- | --- |
| L3 | Adapted, with a Foreign tell | Same mini-player inset: Play ends 12.7 dp above the edge (`light/00-start`) |
| L4 | Adapted | Panes of about 387 dp keep fields and lines bounded. The mini player (about 770 dp) and Entries inside Now Playing still stretch |
| B4 | Adapted, with a Foreign tell | Same as tablet (`behaviour/09-tab`, `11-hover`, `11-right`, `probes/03-f7-03-ctrl-a`) |
| B5 | N/O beyond posture | No freeform or split-screen run on this profile |
| L5 Fold-aware layout | Native (R, T) | Book: the pane boundary moves to the fold (`probes/01b-half-open`); Now Playing puts artwork left and controls right of it (`behaviour/03-0-book`). Tabletop: artwork above the fold, controls below, bar instead of rail (`behaviour/03-1-tabletop`). Hinge tests pass in `AdaptiveLayoutTest` |
| B7 Fold continuity | Native (R) | Playback continues through book, tabletop, closed and flat (2:30, 2:47, 2:58, 3:15 in `matrix.log`). The podcast page survives the same cycle. "Weekend" and its focus survive closing and reopening (`editing/24-f6-03-closed`, `25`) |
| B8 Cover and inner | Native (R) | Cover: compact single pane with the bar (`probes/11-closed`, 1080 × 2424 logged). Inner: rail and two panes |

Notes on the foldable evidence: `behaviour/07-0-book` and `07-1-tabletop` are both landscape half-open, as the brief warned. `behaviour/03-3-flat` to `06-podcast` were captured in reverse portrait, which shifts everything 19.7 dp with the status bar; that is the emulator's rotation, not an app shift. A physical hinge was not observed.

## Scores

### Phone

| Category | Score | Evidence | Principle |
| --- | ---: | --- | --- |
| Typography | 7.4 | One Roboto scale with clear roles: 20 sp titles, 17 sp row titles, 14 sp metadata, 12 sp times. Titles wrap to three lines instead of truncating. Correct punctuation. Held below 8 by the mid-word "Librar / y" wrap in landscape and metadata lines that start with "·" at 200% | hierarchy, craft |
| Hierarchy | 7.4 | Lists lead and chrome is quiet. One filled action per screen. Transport is the largest thing in Now Playing. Held down by five blue actions of equal weight on the Episode page and the dark "1.0×" beside three blue peers | content-first |
| Spacing & density | 7.4 | 16 dp keylines, 72 dp rows and 48 dp targets throughout. Landscape leaves a 105 dp content strip between two bars | craft |
| Color & contrast | 8.0 | Blue means "you can act", neutrals everywhere else, text at 6.5:1 or better, Dark at parity. Selection and focus fills near 1.2:1 keep it out of the top band | color-restraint |
| Iconography | 7.4 | One family, labelled destinations and player tiles, every icon-only control named with a tooltip. Add-to-Playlist and the mini player's Playlist glyph are near twins | conventions |
| Consistency & polish | 7.3 (stability 8.0) | Empty, selected, Cursor, progress and disabled states are all designed. Held down by the landscape states, a top bar that keeps its scrolled tint after rotation (`editing/25`, `26`), "Sleep / Sleep", and the inventory mismatches | craft, stability |
| Clarity | 7.4 | State is written out: "In progress · 2:35 / 45:12", "Active Playlist · 4 Entries · Clear on Played". The owner's artwork-led player costs identity when artwork is only initials. The Add sheet doesn't name the Episode; selection is hidden behind a long press | plain-language |
| Platform fit | **6.9** | Looks 7.8, Behaves 8.3, formula 8.1. Capped at 6.9 by WIN-03 and EDIT-02 | conventions |
| Interaction & feedback | 7.4 (partial: no timings, no live TalkBack) | Drafts survive process death; swipe, drag and long press have alternatives; tooltips. Typing blind in landscape counts here too | forgiveness |
| **Overall** | **7.3** | Serves the task well in portrait and is at home on Android. Limit: lowest category 6.9, so the ceiling is 8.9 and doesn't bind. Landscape holds it down most | |

Stability by appearance: Light 8.0, Dark 8.2, 200% 8.0. No Flow stability failure, so no band limit applies.

### Tablet

| Category | Score | Evidence | Principle |
| --- | ---: | --- | --- |
| Typography | 7.0 | Same scale. Lines run to about 116 characters in the detail pane; at 200% the rail labels fill the rail edge to edge | hierarchy |
| Hierarchy | 6.6 | List-detail and root placeholders give a clear structure. A 732 dp blue bar dominates the Episode page, the mini player reads as five scattered icons, and the directory stops showing where you are | content-first |
| Spacing & density | 6.2 | Phone metrics stretched: row actions sit 630 dp from their titles, the Settings switch 550 dp from its label, action tiles are 187 dp each. Sheets and setup forms are bounded | craft |
| Color & contrast | 7.9 | As phone. The 1.23:1 selection fill matters more here, because it is the only mark of the open item | color-restraint |
| Iconography | 7.4 | As phone | conventions |
| Consistency & polish | **6.8** (stability 7.8) | Capped at 6.9 by CTRL-04. The rail disappears for selection and New View but not New Playlist; the gesture handle crosses Play; the directory mark comes and goes | craft, stability |
| Clarity | 7.0 | Placeholders say what to do. Context is lost when an Episode opens. A full-width anonymous mini player makes the missing name more noticeable | plain-language |
| Platform fit | **6.9** | Looks 6.6, Behaves 7.6, formula 7.3. Capped at 6.9 by SIDE-04 and EDIT-02 | conventions |
| Interaction & feedback | 7.0 (partial) | Hover, resize continuity and draft safety are good. Right-click and Ctrl+A don't do what a keyboard-and-mouse user expects | keyboard-efficiency |
| **Overall** | **6.7** | The adaptive structure is real, but the detail pane is a stretched phone screen. Limit: lowest category 6.2, ceiling 8.2, doesn't bind. Spacing & density holds it down most | |

Stability by appearance: Light 7.8, Dark 8.0, 200% 7.8.

### Foldable

| Category | Score | Evidence | Principle |
| --- | ---: | --- | --- |
| Typography | 7.3 | Two 387 dp panes wrap titles to two or three lines without clipping. At 200% both panes stay, leaving text columns near 110 dp | hierarchy |
| Hierarchy | 7.1 | Balanced panes; Play Now at 355 dp sits right. The mini player is still a strip about 770 dp wide and the directory mark still drops | content-first |
| Spacing & density | 7.0 | Pane widths suit the phone metrics. The cover is as good as the phone | craft |
| Color & contrast | 7.9 | As tablet | color-restraint |
| Iconography | 7.4 | As phone | conventions |
| Consistency & polish | 7.1 (stability 7.8) | Every posture has a designed layout and returns exactly. Held down by the handle across Play, the rail that hides, the dropped mark, and a tabletop player that hides Episode and Entries with no cue | craft, stability |
| Clarity | 7.2 | As tablet, with less stretch | plain-language |
| Platform fit | **6.9** | Looks 7.4, Behaves 8.0, formula 7.8. Capped at 6.9 by SIDE-04 and EDIT-02 | conventions |
| Interaction & feedback | 7.3 (partial) | Media, place and drafts carry across every fold. Same pointer and keyboard gaps as tablet | forgiveness |
| **Overall** | **7.1** | Fold-aware in the ways that matter. Limit: lowest category 6.9, ceiling 8.9, doesn't bind. Platform fit holds it down most | |

Stability by appearance: Light 7.8, Dark 8.0, 200% 7.8. Posture and cover transitions: 8.2.

## Ranked findings

Each is a defect unless marked as a preference.

**1. Phone landscape is not a usable state** (major, WIN-03)

- Target and evidence: phone, `editing/24-f6-03-rotated`, `behaviour/07-rotated`, `behaviour/03-rotated`.
- Measured: at 914 × 411 dp the app shows two panes, a 72 dp mini player and the bottom bar. About 105 dp is left for content. No Episode row shows; "Library" wraps in a 51 dp column; Search Episodes is an 11 dp sliver. With the keyboard up, the focused Name field is hidden and absent from the tree. Now Playing shows transport only, with Speed, Sleep, Episode and Entries off screen and no cue.
- Likely cause: two panes are chosen on width alone, and the bar stack doesn't yield at compact height.
- Smallest fix: at compact height use one pane, and scroll the focused field into view above the keyboard (`bringIntoView` with `imePadding` on the detail pane).

**2. The directory forgets which podcast is open** (major, SIDE-04; tablet and foldable)

- Evidence: tablet `light/31-f2-02-podcast → 32-f2-03-episode`, `dark/22-f2-03-episode`; foldable `light/32-f2-03-episode`, `behaviour/11-right`.
- Measured: Deep Field is filled `#DFE1F9` while its page is open and unfilled once an Episode of it opens.
- Cause: `PodListScreens.kt:443` marks a row only when the route equals `subscription:<id>`.
- Smallest fix: mark the row whose item is the ancestor of the detail route, by remembering the directory origin on the detail stack.

**3. Keyboard and mouse conventions stop short** (major, EDIT-02; B4 on tablet and foldable)

- Evidence: `probes/03-f7-03-ctrl-a` on tablet and foldable, `repeat/04-f7-03-ctrl-a` on phone; `behaviour/11-right` and `matrix.log` on tablet and foldable.
- Measured: Ctrl+A leaves "1 selected". A secondary click on an Episode opens it.
- Cause: Select All is an `onKeyEvent` on the list (`Selection.kt:68`), which never fires when selection started by touch and nothing in the list has focus. No secondary-button handling exists.
- Smallest fix: handle Ctrl+A where Ctrl+Z is handled (`MainActivity.onKeyDown`) while a selection is active, and open the existing Episode menu on secondary click.
- Confidence: the keys were injected, so I can't rule out a harness effect; the source reading supports the result.

**4. The tablet detail pane is a stretched phone screen** (major, CTRL-04; minor CTRL-05 and TYPE-06; L4)

- Evidence: tablet `editing/22-f6-01-new`, `light/31-f2-02-podcast`, `light/32-f2-03-episode`, `probes/22-add-podcasts`, `light/50-settings`.
- Measured: 732 dp Name field and Play Now button, 187 dp action tiles, about 116 characters a line, a switch 550 dp from its label.
- Cause: detail content uses `fillMaxWidth`. The 560 dp wrapper at `AdaptiveFrame.kt:95` is applied only to setup.
- Smallest fix: wrap detail content in that same wrapper, start aligned.

**5. The mini player ignores the navigation-bar inset and spreads across the window** (L3 tell; tablet and foldable)

- Evidence: tablet `light/00-start`, foldable `light/00-start`.
- Measured: Play ends 13 dp (tablet) and 12.7 dp (foldable) above the screen edge, with the gesture handle drawn across it. Five controls span 1168 dp at 280 dp intervals on tablet.
- Cause: a fixed 72 dp column with `SpaceEvenly` and no inset (`PlayerPresentation.kt:179`); in bar layouts the navigation bar absorbs the inset, in rail layouts nothing does.
- Smallest fix: add `windowInsetsPadding(WindowInsets.navigationBars)` when the rail is showing, and cap the transport group at 560 dp.

**6. Selection and the View editor remove the rail and slide the screen 80 dp** (polish; tablet and foldable)

- Evidence: `probes/01-f7-01-podcast → 02-f7-02-selected`, `editing/05-return → 06-new-view`.
- Measured: 33 labelled elements move 80 dp left; the row under the finger moves with them. New Playlist keeps the rail.
- Smallest fix: keep the rail's width reserved, or keep the rail and disable it, while contextual chrome is up.

**7. Player controls scroll out of view with no cue** (polish; phone landscape and foldable tabletop)

- Evidence: phone `behaviour/03-rotated`, foldable `behaviour/03-1-tabletop`.
- Measured: Episode and Entries are absent from the tree in tabletop; all four tiles are absent in phone landscape.
- Smallest fix: put the four tiles in one row at compact height, or let the last visible row peek.

**8. Help and copy slips** (minor; all targets)

- START-03: the import paragraph on Add podcasts (`probes/22-add-podcasts`). Move it to the import control in Settings.
- COPY-04: settle "Now playing" against "Now Playing", and one case for button labels.
- The Sleep sheet's first label repeats its title (`player/03-f4-03-sleep`). Drop the label or say "Stop playback after".
- The Add sheet doesn't say which Episode is being added (`light/36-f2-07-add`). Add the title as a supporting line.

**9. Keyboard focus is faint** (polish; all targets)

- Evidence: `behaviour/09-tab`, `10-second-tab` on each profile.
- Measured: the focus layer is `#E4E2E8` on `#FAF8FF`, 1.22:1. On the rail it differs from the selected pill only by hue.
- Smallest fix: a 2 dp ring in the primary colour on focus.

**10. Directory selection is a 1.23:1 fill** (polish; tablet and foldable)

- Measured: `#DFE1F9` on `#FAF8FF`; about 2.0:1 in Dark. It is exposed as selected to accessibility (D).
- Smallest fix: add a leading bar, as the Cursor row already has.

**11. Smaller items**

- Top bar keeps its scrolled tint after rotating back (phone `editing/25-f6-04-restored`, `26`).
- Episodes can be selected only by long press, while Subscriptions have a visible Select row.
- Moving the Cursor reflows two rows by 10 to 20 dp. Reserving the label line on every row would stop it.
- The stock slider is 44 dp tall.
- Library's overflow menu holds one item.
- Foldable `editing/10-f5-01-search`: an unnamed, focusable 48 dp blank row above the keyboard. Cause not established.

**Preferences, not defects.** At 200% on the foldable I would drop to one pane rather than keep two 110 dp text columns. On the Episode page I would make Add, Mark Played, Star and Download quieter than Play Now.

## Highest-impact opportunity for each target

**Phone: design landscape as a state.** One pane at compact height, the mini player merged into the navigation row, and Now Playing as artwork beside controls with all four tiles in a row. Side by side with a Google media app in landscape, a better result shows three or more Episode rows and a visible field above the keyboard. This removes the WIN-03 cap.

**Tablet: bound the detail pane and spend the rest on context.** Cap detail content at 560 to 640 dp, keep the podcast's Episode list visible beside an open Episode, and dock playback as a bounded panel under one pane instead of a strip under both. Side by side with Solid Explorer or Google Calendar on a tablet, a better result shows the open podcast still marked, the Episode list still on screen while one Episode is read, and controls grouped within reach of each other. This removes the CTRL-04 and SIDE-04 caps and lifts Spacing & density, the lowest category.

**Foldable: finish the half-open poses.** In tabletop, fit every control below the fold without scrolling. In book, show Entries on the second half beside Now Playing. Keep the mini player inside one pane and clear of the gesture area. Side by side with Google Calendar on a foldable, a better result shows a device half open on a table with everything reachable on the lower half, and a queue you can see while the controls stay put.

## Evidence gaps and limits

- **Not observed, marked N/O.** Physical hinge, live TalkBack and Switch Access, physical performance, frame timings, timed typing, release footprint, reduced motion, Android's contrast setting, predictive Back animation, split-screen, connected displays, drag and drop, and any error, confirmation, Undo or permission prompt on screen.
- **Blockers left open.** KEY-01 and DRAG-03 can't be settled from two Tab presses and no drop. FLOW-03 had no late completion to test.
- **Keyboard results rest on injected keys.** Finding 3 is supported by source but was not confirmed with a physical keyboard.
- **Review depth.** I opened every phone capture, and 74 tablet and 66 foldable captures; the rest were compared from their trees only. Most screenshots were read on reduced contact sheets, with full-resolution crops for findings 1, 2, 5 and 9.
- **Credit given from source alone is marked (D).** That covers the Sharesheet, notification permission, app shortcuts, the media session and the accessibility actions for swipe and reorder.
- **Not consulted.** Other reviewers' reports, earlier PodList grades, issue records and history. I ran no build, device or sandbox and changed no file but this one.
