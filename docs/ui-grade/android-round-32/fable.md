# PodList Android round 32: Fable review

## Calibration (fixed before any PodList material was opened)

| Reference image | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---|---|---|---|---|---|---|
| Things, `examples/screenshots/things/02-project-headings.png` | 8.8 | 8.9 | 9.0 | 8.2 | 8.6 | 8.8 | 8.4 |
| BBEdit, `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png` | 7.2 | 7.0 | 7.2 | 6.6 | 6.0 | 6.9 | 7.3 |

Both images were opened and scored against `guidelines/rubric.md` at UI_Guidelines commit `05ce726`.

## Status: partial audit, no grade

**I could not grade any of the three targets. Every Overall is N/O.**

The round-32 captures were deleted while this review was in progress. I reviewed **0 PodList screenshots and 0 UI Automator or Compose trees**. Nothing below is a visual judgement, and no number in this report is a PodList score.

What happened:

- **16 Dec 2026:** I verified the evidence. All 11 `SHA256SUMS` digests matched the BRIEF table (APKsim `3cf602b5…`, phone `b78f5b77…`, tablet `42bdda79…`, fold `8570d791…`, three supplements, three fallbacks, the tablet replay), and `shasum -c` found no bad file in any manifest. `source.sha256` over `frozen/` had no failures. I had not yet opened an image when the session was interrupted.
- **16 Dec 2026, 15:57–15:58:** `podlist-grading/android-35-handoff/prune.py --delete` removed every image, its sidecar `.xml`/`.json` tree and the capture tarballs from rounds 20–34. `retired-captures.tsv` lists 1,552 round-32 files. The folder is git-excluded, so they can't be recovered from the repository.
- **18 Dec 2026:** On resuming I found no PNG and no tree left under `podlist-grading/android-32/`. `frozen/` is intact (`source.sha256` still verifies), and `input/app.apk` still hashes to `2b911411…e69cb`.

What survives, and what this report rests on:

| Class | What it is | What it can show |
|---|---|---|
| **C** | Frozen source and `frozen/docs/design/android.md` | What the build declares: tokens, sizes, handlers, wording |
| **L** | Per-target action logs from the emulator runs (`connect`, `light`, `matrix`, `extra`, `probes`, `feedback`, `lifecycle`, supplement, fallback, replay). Each step records only its first 10 and last 6 accessibility labels | That a step ran, which labels were present, process ids, window configuration. Not position, size, colour, focus or clipping |
| **T** | `tests.txt` per device and `checks/TEST-*.xml` | That named tests passed. I did not audit the assertions |
| **Index** | `inventory.tsv` (769 pairs: 377 platform, 177 control, 174 visual, 35 reference, 3 fallback, 3 diagnostic) and `comparison.tsv` (93 anchors) | What was captured and how APKsim compared with the emulator |

I did not substitute `podlist-grading/android-35` captures. They come from a later build.

## Disclosures

- **Prior score exposure:** none. I saw no PodList score, grade or review finding from any round.
- **Startup memory:** a session hook printed a preview of project memories (emulator and build notes, and later a list that names reviewers and where grading outputs live). None held a score. I did not open the persisted hook output and did not use any of it.
- **Not opened:** `astra.md`, `UI-GRADE.md`, other rounds' reports, issue records and git history. I saw one-line commit subjects and file names in the git status only.
- **Opened outside the brief's evidence list, to locate the missing files only:** `podlist-grading/android-35-handoff/prune.py` and `retired-captures.tsv`.
- **Read but not relied on:** orchestrator-side derived logs in `android-32/` (`measurements.log`, `controls.log`, `recovery.log`, `index.log`, `caption.log`). They are another party's measurements of images I can't check, so they don't support any verdict here.
- **Calibration reading:** I read `CRITIQUE.md`, `rubric.md`, `core-checklist.md`, `platform-fit.md`, `principles.md`, `anti-patterns.md`, `color.md`, `exemplars.md`, the Android platform-fit grade page, the Android gallery page and the Android research files. I did not open `contrasts.md`, `worked-critique.md` or the individual Android app grades.
- **Trees alone:** no verdict relies on a tree, because none survive. Thirty-three checklist passes rely on source or labels with no image.

## Frame

- **Task:** find Episodes through Views or the Library, build Playlists, and control playback, on one device or with a private server.
- **Targets:** Android phone, tablet and book-style foldable, each graded separately.
- **Era:** captured on Android 16 (API 36) emulators and APKsim Android 17 (API 37). Debug APK 0.1.0, compile SDK 37.2, target API 37, minimum 34. Compose BOM 2026.09.00, Material 3 1.4.0, plain Material 3 with no Expressive components (optional on Android).
- **Devices:** Pixel 7 (1080 × 2400, 420 dpi), Pixel Tablet (2560 × 1600, 320 dpi), Pixel 9 Pro Fold (inner 2076 × 2152, 390 dpi; cover 1080 × 2424).
- **Posture:** a sovereign personal media tool with a transient player.
- **Audience:** perpetual intermediates.
- **Nearest exemplar:** Things.
- **Character, fixed by the owner:** three destinations (Views · Playlists · Library), View terminology, PodList blue, artwork-led players without podcast or Episode names. I treat none of these as findings.

## Flows

No FLOW measurement is possible: positions, focus and scroll were in the trees. What the logs do show, per flow:

| Flow | Phone | Tablet | Fold | Evidence |
|---|---|---|---|---|
| Setup and first play | Ran | Ran. APKsim's "Play" anchor was 4.5 dp off the emulator, so this flow would have needed the three emulator `fallback` frames | Ran | `comparison.tsv`, `*/connect.log` |
| Light, dark and 200% text passes | Completed | Completed | Completed ("DONE dark", "DONE large") | `*/light.log`, `*/matrix.log` |
| Search (F5) | "quiet" → 1 Episode, **Save as a View** offered; query kept through detail and Back | Same | Same. On the cover the script typed twice ("quietquiet" → 0 Episodes and a clear empty state); a script error, not an app defect | `*/extra.log`, `fold/matrix.log` |
| Draft across rotation or fold (F6) | Draft "Weekend" kept through rotation | Kept through rotation | Kept through closing the fold | `*/extra.log`. The process id is unchanged afterwards, so F6 was not a process kill |
| Selection (F7) | Long press → "1 selected" with five actions; Ctrl+A → "5 selected"; Back leaves selection | Same | Same | `*/probes.log` |
| Playlist tabs (F8) | Entries, History, Listening Timeline; History's empty state has **Show Entries** | Same | Same | `*/probes.log` |
| Process death (F9) | Draft "Outdoors" restored after `am kill` (pid 12045 → 12262) | Restored (12707 → 12947), rail and directory still beside the editor | Restored (14590 → 14802), same | `*/lifecycle.log` |
| Feedback and Undo (F10) | Duplicate name → inline error; Enter → "Created Playlist “Outdoors”" + Undo; Ctrl+Z → "Moved Playlist “Outdoors” to Trash" + Redo; Ctrl+Shift+Z → "Restored Playlist “Outdoors”" | Same | Same | `*/feedback.log`, `supplement/*/toolbar.log` |
| Sync failure | One 503, then recovery; "retry present True" | First run sent no request in the window; the replay run is the tablet's evidence | Ran | `phone-sync.log`, `tablet-sync.log`, `replay/tablet/replay.log` |
| Fold postures | – | – | Playing through book → tabletop → closed → flat: expanded player kept, Position 0:24 → 0:36 → 0:59 → 1:11 → 1:28, still playing | `fold/matrix.log` |
| Freeform window | – | Window requested at 388 × 690 dp (`mode=freeform`); the Playlist's labels were still present | – | `tablet/probes.log` |

Capture gaps inside the logs themselves:

- **Contrast was not established.** `feedback.log` records "original contrast null / secure contrast 1.0" and a blank UI mode on all three targets.
- **Keyboard focus was not logged.** The Tab and Shift+Tab steps show unchanged labels and no focused node.
- **The tablet device tests failed first time.** 2 of 6 timed out after 10,000 ms (`tablet/first-attempt.txt`); the rerun passed 6 of 6. Phone and fold passed 6 of 6.

## Cross-screen inventory

Position, size and colour inventories are N/O. Wording is the only inventory I can make:

| Element | Wording seen | Consistent? |
|---|---|---|
| Destinations | Views · Playlists · Library on every logged screen of all three targets | Yes |
| Row actions | Episode: Play now, Add to a Playlist, Select Episode. Entry: Add to a Playlist, Remove from this Playlist, Move up, Move down. Overflow: Download, Share Episode | Yes |
| Add sheet | Playlists, New Playlist, Play next, Play last | Yes |
| Empty states | "No History yet. Finish an Episode from Entries to build it." / "No Subscriptions yet. Subscribe to podcasts to fill Views with their Episodes." / "No Episodes match this Search. Try another word or clear Search." Each has an action | Yes |
| Player announcement | "Deep Field · The quiet edge of the solar system · Entry 1 of 4" on both mini and expanded players | Yes |
| Field labels | "Name", "Search the Library", "Podcast name or feed address" | Yes |
| **Undo and Redo** | Message "Created Playlist…"; Undo's result "Moved Playlist … to Trash"; Redo's toolbar label "Redo: Created Playlist…"; Redo's result "Restored Playlist…" | **Mismatch:** three verbs for one action and its reversal |
| Punctuation | `strings.xml` has no `...` and no straight apostrophe | Yes |

## Checklist

Verdicts use C, L and T as defined above. **Every pass means "the source or the labels satisfy the check"; none was confirmed on a rendered screen.** Source is shared, and the log outcomes matched on all three targets, so one table serves them; the single difference is SIDE-04.

| ID | Verdict | Basis |
|---|---|---|
| FLOW-01 – FLOW-07 | N/O | Need positions, focus and scroll from the trees |
| KEY-01 | N/O | Keyboard-only operation not logged |
| KEY-04 | N/O | Focus order and indicator not logged |
| KEY-06 | pass | C: Ctrl with F, P, A, Z, matched by key code |
| KEY-07 | N/O | Paging keys not exercised |
| KEY-08 | pass | L + C: Keyboard shortcuts sheet lists all five; `onProvideKeyboardShortcuts` |
| DLG-01 | pass | C: two alert dialogs in the app; deletion uses Trash with Undo |
| DLG-02 | pass | C: "Show download progress?" with a one-sentence reason |
| DLG-03 | pass | C: Continue / Not now; no OK, Yes or No strings |
| DLG-04 | pass | C: "Not now" and outside-tap both dismiss safely. Esc unobserved |
| DLG-05 | N/A | No destructive alert exists |
| DLG-07 | N/O | Sheet button sets need the screens |
| DLG-09 | N/O | Menu anchoring needs the screens |
| CTRL-02 | N/A | No checkbox hierarchy |
| CTRL-03 | pass | C + L: outlined fields keep their labels; no secret input found |
| CTRL-04 | pass | L: duplicate name reported inline at the field |
| CTRL-05 | N/O | Pressed states need the screens |
| CTRL-06 | pass | L + C: menus hold related commands; Add and Play stay on the row |
| CTRL-07 | pass | C + L: "Search the Library" names the scope; no history shown |
| CTRL-08 | pass | C: determinate progress when a total is known, indeterminate otherwise; downloads can be stopped |
| LIST-01 | N/A | No columnar data |
| LIST-02 | pass | L: each list has a contextual heading |
| LIST-03 | N/O | Sorting not exercised |
| LIST-04 | N/A | No dense multi-column rows |
| LIST-05 | N/O | Disclosure state across sessions not exercised |
| LIST-06 | N/O | Selection highlight needs the screens |
| LIST-07 | N/O | List keyboard behaviour not logged |
| DATA-01 | pass | L: drafts survive rotation, fold and a real process kill |
| DATA-04 | pass | L: Ctrl+Z and Ctrl+Shift+Z reverse and reapply. One step observed; depth unobserved |
| DATA-05 | pass | L: Undo returns to the directory and reports the result |
| DATA-06 | pass | L: route, panes and draft restored after the kill. Scroll position unobserved |
| DRAG-01 | pass | C + L: drag handle plus Move up and Move down in the menu and as accessibility actions |
| DRAG-03, DRAG-05, DRAG-06 | N/O | No drag was captured in the logs |
| PTR-03 | N/O | Pointer shape not observable |
| PTR-04 | pass | C: every icon button is wrapped in a labelled tooltip |
| APPEAR-03 | N/O | Contrast setting never took effect in the run |
| APPEAR-04 | N/O | Rendered contrast needs pixels. Token pairs are listed under findings |
| APPEAR-05 | N/O | Reduced motion not exercised |
| APPEAR-09, APPEAR-10 | N/O | Need the screens |
| APPEAR-11 | N/O | Loading and transition frames gone |
| TYPE-02 | pass | C: system font, Regular to SemiBold |
| TYPE-03 | pass | C: smallest style 12 sp, all sizes in sp |
| TYPE-05, TYPE-06 | N/O | Leading and measure at 200% need the screens |
| TYPE-07 | pass | C: no capitalised labels; underline only on links; italic only inside show notes |
| TYPE-08 | pass | C: curly quotes, no three-dot ellipsis |
| COPY-01 | pass | L + C: specific verbs, steady domain terms. See the Undo wording finding |
| COPY-02 | pass | L: duplicate-name error sits at the field and says what is wrong |
| COPY-03 | pass | L: every empty state has a next step |
| COPY-04 | pass | L + C: one capitalisation scheme; domain nouns capitalised throughout |
| COPY-05 | N/A | No generated content |
| AX-01 | N/O | Names, roles and states were in the trees. Source labels every icon button with a role (blocker-class check, so I won't pass it unseen) |
| AX-02 | N/O | Needs the screens |
| AX-04 | pass | C: menu and accessibility-action alternatives for drag, swipe and long press |
| AX-05 | N/A | No critical audio-only information |
| START-01 | N/O | Launch timing and first frame gone |
| START-02 | pass | L: Getting started has Hide and reveals Views. Persistence across launches unobserved |
| START-03 | N/O | Needs the screens |
| START-04 | pass | C: the notification request is raised only from a download |
| START-05 | pass | C: "Allow notifications to see download progress and stop a download." then Continue |
| START-06 | pass | L: the local profile works with no account |
| START-07 | N/A | No account creation |
| EDIT-02 | pass | L + C: Ctrl+A selects all in an active selection; fields are system text fields |
| EDIT-05 | N/O | Copy representations not exercised |
| WIN-03 | N/O | Clipping and overlap need the screens |
| TOOL-06 | N/A | No toolbar or panel can be hidden |
| SIDE-03 | N/A | No pane can be hidden |
| SIDE-04 | N/A phone; N/O tablet and fold | Directory highlight needs the screens |
| SET-01 | pass | C: one Settings screen with sections |
| RESP-01, RESP-02 | N/O | No timing evidence |
| FOOT-02 | N/O | No scrolling measurement |

**Totals**

| Target | Pass | Fail | N/A | N/O | Coverage |
|---|---|---|---|---|---|
| Phone | 33 | 0 | 10 | 38 | 33 / 71 = 46% |
| Tablet | 33 | 0 | 9 | 39 | 33 / 72 = 46% |
| Fold | 33 | 0 | 9 | 39 | 33 / 72 = 46% |

Read the zero with care: no failure was *observable*. Every check that needs a screen, a tree or a timing is N/O, and that includes all seven flow-stability checks and the blocker-class AX-01.

## Android signals

**Looks.** All N/O on every target. What the source declares, for the next reviewer to confirm on screen:

| Signal | Target | Verdict | Source says |
|---|---|---|---|
| L1 Navigation | all | N/O | Bottom bar with three destinations; rail from 600 dp wide and 320 dp tall |
| L2 Visual language | all | N/O | Plain Material 3 with a static PodList-blue scheme, no dynamic colour |
| L3 Density, text, system frame | all | N/O | 48 dp icon buttons, 12 sp minimum, `enableEdgeToEdge()`, `imePadding()`, `adjustResize` |
| L4 Uses the window | tablet, fold | N/O | `ListDetailPaneScaffold` at 840 dp, 592 dp detail column; `AdaptiveLayoutTest` 59 of 59 pass |
| L5 Fold-aware layout | fold | N/O | `FoldingFeature` read in the frame and the player; an emulator can't show a physical hinge in any case |

**Behaves.** Label-level and source evidence only.

| Signal | Target | Verdict | Evidence |
|---|---|---|---|
| B1 System navigation | all | Native on what was logged | Back leaves selection and returns from detail with the query kept (`*/probes.log`, `*/extra.log`); `PredictiveBackHandler` and `enableOnBackInvokedCallback`. The predictive animation is unobserved |
| B2 Preferences and access | all | N/O in the main | Dark and 200% runs completed, but TalkBack names were in the trees and the contrast step never took effect |
| B3 System surfaces and lifecycle | all | Native | Draft restored after a real kill (`*/lifecycle.log`); Sharesheet through `Intent.createChooser`; notification asked in context; three static shortcuts |
| B4 Input parity | tablet, fold | Adapted, partly N/O | Ctrl+F, Ctrl+P, Ctrl+A, Ctrl+Z, Ctrl+Shift+Z worked; right-click opened Play now / Add to a Playlist / Select Episode (`tablet/matrix.log`, `fold/matrix.log`). Visible focus is N/O. Space doesn't toggle playback (see findings) |
| B5 Windowing and transfer | tablet, fold | N/O in the main | A 388 × 690 dp freeform window kept the Playlist's labels; rotation kept the draft; OPML drop exists in Settings. Layout in the small window and the caption bar are unobserved |
| B6 Connected displays | tablet, fold | N/O | Not exercised |
| B7 Fold continuity | fold | Native | Player and playback carried through four postures with Position advancing; draft kept through closing (`fold/matrix.log`, `fold/extra.log`) |
| B8 Cover and inner displays | fold | N/O | Cover flows ran at 1080 × 2424; the cover layout itself is unobserved |

**Platform fit:** N/O on all three targets. The formula needs Looks, and Looks is unobservable. The rubric allows "looks only" when behaviour is missing; it has no "behaves only" form, and I won't invent one.

## Scores

| Category | Phone | Tablet | Fold | Why |
|---|---|---|---|---|
| 1. Typography | N/O | N/O | N/O | No rendered text seen |
| 2. Hierarchy | N/O | N/O | N/O | No screen seen |
| 3. Spacing & density | N/O | N/O | N/O | No screen or bounds seen |
| 4. Color & contrast | N/O | N/O | N/O | Tokens only; no pixels |
| 5. Iconography | N/O | N/O | N/O | No icon seen |
| 6. Consistency & polish | N/O | N/O | N/O | No inventory beyond wording. Stability sub-score N/O in light, dark and 200% text: the flow runs exist only as label logs |
| 7. Clarity | N/O | N/O | N/O | Wording is sound, but Clarity is judged on the screen |
| 8. Platform fit | N/O | N/O | N/O | Looks N/O |
| 9. Interaction & feedback | N/O | N/O | N/O | Undo, drafts and shortcuts are evidenced; focus, TalkBack, timing and pressed states are not |
| **10. Overall** | **N/O** | **N/O** | **N/O** | No scored category |

**Caps:** none applied, because no check failed. That is a statement about the evidence, not about the app.

## Findings

Ranked by consequence. Only the first is certain. The rest are source traces and label observations; none was confirmed on a screen, and none is a checklist failure.

| # | Target | Kind | Evidence | Problem | Check or principle | Likely cause | Smallest fix |
|---|---|---|---|---|---|---|---|
| 1 | all | **Evidence gap (blocking)** | `podlist-grading/android-35-handoff/prune.py`, `retired-captures.tsv` | All 769 round-32 image and tree pairs were deleted mid-review | "Evidence or no score" | The prune covered rounds 20–34 while round 32 was still out for review | Exclude a round from pruning until every reviewer has reported; or re-capture this build from `input/app.apk` and the scripts in `input/` |
| 2 | tablet, fold | Likely defect, unconfirmed | `MainActivity.kt` `onKeyDown`; no `KEYCODE_SPACE` or `Key.Spacebar` handler in the app | Space doesn't play or pause; only Ctrl+P does | B4; Android's large-screen quality guidance expects Space for media | Shortcut set was designed from the Mac list | Toggle playback on Space when no text field or button holds focus |
| 3 | all | Implementation risk | `AppModel.kt:667–694` | The sync loop wakes every 60 s for the life of the process, whether or not the app is visible, with a fixed interval and no backoff after failures | Footprint (FOOT group) | The loop lives in the Application-scoped model | Pause the timed wake while the process is in the background and nothing is playing; back off on repeated failure |
| 4 | all | Implementation risk | `MainActivity.kt:236–244` | System contrast strengthens four roles only (primary, onSurfaceVariant, outline, outlineVariant). Containers, the subscribed green and error don't change | APPEAR-03 | Contrast handled by interpolation, not by medium and high schemes | Supply Material's medium- and high-contrast role sets for both themes |
| 5 | all | Implementation risk | Theme tokens in `MainActivity.kt`; `tools/contrast.py` | `outlineVariant` is 1.62:1 on the light surface and 1.99:1 on the dark one (1.76:1 on dark `surfaceContainer`, where it outlines popup menus). Every declared text pair is 4.5:1 or better | APPEAR-04, APPEAR-10 | Decorative token used as a boundary | Use `outline` (4.25:1 light, 5.83:1 dark) wherever the line is the only edge of a control or menu |
| 6 | all | Observed, minor | `*/feedback.log`, `supplement/*/toolbar.log` | Undo of "Created Playlist" reports "Moved … to Trash"; Redo is labelled "Redo: Created Playlist…" and reports "Restored…" | COPY-01 | Messages name the stored effect, labels name the original action | Name the original action in both: "Undid: Created Playlist “Outdoors”" and "Redid: Created Playlist “Outdoors”" |
| 7 | all | Design preference, unobserved | `PodcastPageScreen.kt:468` | In short windows the Podcast search field opens inside an untitled alert dialog with only Done | DLG-01 in spirit | Workaround to keep the field above the keyboard | Use the top-bar search field or a docked search bar |
| 8 | all | Implementation risk | `ReadModel.kt` `ScreenData` | One snapshot of map-typed rows with deep equality serves the whole library, so any refresh may re-compare every visible list | FOOT-02 | Single read model | Measure first; if it shows, keep row identity stable across refreshes |
| 9 | all | Capture gap | `*/feedback.log` | The contrast setting never changed, and Tab steps logged no focused node | APPEAR-03, KEY-04 | Script set the wrong setting; focus not recorded | Verify the setting took effect before capturing; log the focused node |
| 10 | tablet | Capture gap | `tablet/first-attempt.txt`, `tablet-sync.log` | Two device tests timed out on the first run, and the first 503 probe sent no request | Test reliability | System UI held focus; timing of the probe | Wait for app focus before the test; assert the request was sent |

Source strengths worth keeping, also unconfirmed on screen: playback progress is collected by the player alone; every flow is collected with the lifecycle; Search cancels a stale query before it can publish; drafts are written in `onSaveInstanceState` and flushed in `onStop`.

## Highest-impact design opportunity per target

I can't name a visual opportunity for any target without the screens. These are the behavioural ones the surviving evidence points to, as hypotheses to test on a new capture:

- **Phone:** make Undo and Redo speak with one voice (finding 6). It is the app's main safety net and is used in place of every confirmation.
- **Tablet:** finish keyboard parity: Space for playback, and a confirmed visible focus ring through rail, directory and detail (findings 2 and 9).
- **Fold:** the posture continuity is the strongest thing in the logs. Confirm on screen that the tabletop and book layouts place the player's controls clear of the hinge, which is the one thing neither the logs nor an emulator can show.

## Recommendation

Don't use this report as a round-32 grade. Either re-capture the frozen build (`input/app.apk`, SHA-256 `2b911411…e69cb`) and re-run the review, or retire round 32 and review the current round. In both cases, hold the captures until every reviewer has written a report.
