# PodList for Android, round 30 · 16 December 2026

Independently grade **Android phone, Android tablet and Android foldable**. Write only your assigned report in this directory. The other reviewers share this checkout. Do not consult their output, other PodList grades, issue records, history, or prior evidence. Do not run builds, launch devices, start sandboxes, delegate or modify the app. The exercise ends with your recommendations.

## Method and calibration

Use the local read-only project `~/Documents/UI_Guidelines` at `05ce726`. Follow the **full audit** and report format in `CRITIQUE.md`. Read its `AGENTS.md`, `README.md`, and these sources.

- `guidelines/rubric.md`, `guidelines/core-checklist.md`, `guidelines/platform-fit.md` including the era, scoring and all Android sections, `guidelines/principles.md`, `guidelines/anti-patterns.md`, `guidelines/color.md` and `guidelines/exemplars.md`
- `examples/gallery/android.md`, `examples/grades/README.md`, `examples/grades/platform-fit/android.md` and its linked Android grades
- `research/android-platform.md` and `research/material-expressive-and-fluent.md`. Read `research/ui-implementation.md`, `research/cross-platform-ui-construction.md` and `research/swiftui-construction.md` for the relevant shared implementation principles. Trace likely responsiveness or stale-state issues through the Compose code, distinguishing implementation risk from observed behaviour. Use `examples/contrasts.md` and `examples/worked-critique.md` as needed.

Ignore any automatic startup context about prior reviews or scores and disclose any such exposure. Before viewing PodList, open both `examples/screenshots/things/02-project-headings.png` and `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png`. Score each on the seven visual categories as in the calibration section of the grades README. Start your report with these 14 numbers. For the actual audit, compare like tasks and densities with Android examples. Apply Android conventions throughout.

## Frame

PodList lets listeners find Episodes through Views or Library, build Playlists, and control playback. It can run on one device or connect to a private server. Use the frozen source snapshot at `podlist-grading/android-30/frozen/` for `apps/android/app/src/main`, the test assertions and `docs/design/android.md`. Paths within that snapshot mirror the checkout. The manifest `podlist-grading/android-30/source.sha256` uses paths relative to the snapshot. Respect the owner's three destinations, View terminology, PodList blue and artwork-led players without visible podcast or Episode names. Score their effects, including any accessibility cost, and propose improvements within those choices.

This is the working tree based on `f98800b0`. All three installs used the **same** debug APK, version 0.1.0, SHA-256 `4e70674102c32eb9f6e53e567e931407d2d8187468da0d482be75930bd270760`. It uses compile SDK 37.2, target API 37, minimum 34, Compose BOM 2026.09.00 and Material 3 1.4.0. Platform captures ran on Android 16, API 36, Google APIs x86_64, SwiftShader, English, one isolated regular Boat VM per profile. The fixture replays fictional demo data locally. It serves a single silent MP3 for all Episodes, whose feed metadata varies. See `input/fixture.py` and `input/seed/library.json`. It cannot establish audio quality, publisher behaviour or production sync reliability.

| Folder | Emulator | Initial display | Android platform signals |
| --- | --- | --- | --- |
| `phone` | Pixel 7 | 1080 × 2400 at 420 dpi | L1–L3, B1–B3 |
| `tablet` | Pixel Tablet | 2560 × 1600 at 320 dpi | Phone plus L4, B4–B6 |
| `fold` | Pixel 9 Pro Fold | 2076 × 2152 at 390 dpi, cover 1080 × 2424 | Phone and tablet plus L5, B7–B8 |

## Evidence

On the tablet an Android System UI dialog held focus during startup and one of six instrumentation checks timed out. Inspect `tablet-startup.png`, `tablet-startup.log`, `tablet-startup-wait.log` and `tablet/first-attempt.txt`. After choosing Wait, all six passed on the same installation. The tablet tour uses this rerun.

Open `podlist-grading/android-30/` in this checkout. Raw evidence stays local. Use the shared `inventory.tsv` to locate captures. Inspect the actual PNGs for each layout, appearance and transition. Each emulator frame has a matching UI Automator XML with labels, classes, actions, focus and pixel bounds. Filenames describe the input attempted. Judge the resulting screen. Numbering is local to a folder and gaps can mean an already open detail or an unavailable action.

Use the index to distinguish the two runtimes. Each target also has a flat Android 17 API 37 APKsim run on a shared small Boat VM, with the identical APK and fictional replay inputs. Its PNGs are paired with Compose JSON. Open actual images in each appearance and for each flow. Disclose how many images you reviewed and any reliance on trees alone.

The frozen set contains 741 image and tree pairs. Each digest identifies the manifest itself. Paths within each manifest are relative to its directory.

| Manifest | Pairs | SHA-256 |
| --- | ---: | --- |
| `sim/SHA256SUMS` | 177 | `17e1874dca94e50b3e54e0afcacfada16df7109e2244d8a3afe7f4628ffa550a` |
| `phone/SHA256SUMS` | 175 | `cecb06f6fd28b8be7d0998ecde8b708810979e8bd21f5f837670ee14b4ac4b20` |
| `tablet/SHA256SUMS` | 177 | `ae0410c7f22fdb87c127fc051c08ea8b69e7fb523bd284cdea4c6bb0d6c27a4a` |
| `fold/SHA256SUMS` | 191 | `ce0dd96e0166504a6625b96a592547620d1c92fcb3731d3649390b5095929ef6` |
| `supplement/fold/SHA256SUMS` | 3 | `cd2c84aac3007d23402f0c0a4bdd993ac0d978b669708187e9349a03160366e2` |
| `supplement/phone/SHA256SUMS` | 3 | `a79574cabe5f1d2f09eb6a4dcdecd26cdc56329197fb6f9fcad38564c3a52398` |
| `supplement/tablet/SHA256SUMS` | 3 | `146e323e9569aaa56d56ced577edbf462f83afa13a1d108a12eaec771b875e92` |
| `fallback/fold/SHA256SUMS` | 4 | `4d7b7ec370b153cac62319561c803bfd10d0015994b4d009025609b73308ff0c` |
| `fallback/phone/SHA256SUMS` | 4 | `be84401a5971385056848a84065370436fb831d536b67cf83129c550230cc453` |
| `fallback/tablet/SHA256SUMS` | 4 | `b73da79e0ccd6679c3f9683928b4f30e2631041ba4554575b2ce5491cb05d801` |

- Judge settled app content at 100% in light and dark from APKsim rows marked `visual`. Judge Android system edges, gesture clearance, keyboard, focus, actual input, large text, state recovery, window resizing and all fold transitions only from emulator images and XML. Simulated bars obscure the bottom of the frame. The simulated unfolded display has no hinge.
- Compare each `reference` with its counterpart. The named rectangle measurements are in `comparison.tsv`. When an anchor is missing or differs by more than 2dp the entire target, appearance and flow uses emulator `fallback` frames. Ignore corresponding `diagnostic` images for scores. If you find any other material discrepancy, use the complete corresponding emulator sequence and explain why. Keep before and after steps on one runtime. Do not score both copies.
- APKsim uses in-app appearance changes, which can show Undo. The emulator uses the system switch. Playback position and the clock can differ. Inspect labels, actual contents and logged outcomes before drawing conclusions from scripted step names.

| Folder | What to inspect |
| --- | --- |
| `setup` | Fresh launch, connection form and first populated screen |
| `light` | Default scale. F1 starts playback from a Playlist. F2 opens a podcast, Episode, menu and Add sheet. F3 opens a View and Add sheet. Also Settings and Back. |
| `player` | Light F4 opens Now Playing paused, Sleep and Entries, attempts to open and dismiss the Playlist switcher, then returns to the mini player. This separate sequence avoids a moving clock during the still capture. |
| `behaviour` | Playing through rotation or folding, podcast detail through the same transitions, Tab twice, then pointer hover over Play now and secondary click on an Episode on larger devices |
| `dark`, `large` | Dark at 100% and light at 200% system font scale. F4 then F1–F3 including menu and transport actions. Each destination can retain its place. |
| `editing` | Settings, creation, F5 Search and F6 Playlist draft across a window change and a background/reopen attempt |
| `probes` | Long press and Ctrl+A, scrolling, Playlist tabs, window or cover probes including dark, enlarged text and Search attempts on the cover and a separate fresh local profile |
| `lifecycle` | F9 types “Outdoors” into a new Playlist on a fresh local profile. See `lifecycle.log` for process IDs before Home, after the kill request and after reopening. |
| `feedback` | F10 attempts duplicate-name validation and correction on the restored local draft, submission, Ctrl+Z, Ctrl+Shift+Z, a system contrast change and Tab, Tab, Shift+Tab. Later probes attempt dark and enlarged keyboard traversal, another Undo, the toolbar action after a delay and Settings help. See `feedback.log`. |


On the local profile, probes/20, 20a and 20b attempt the initial Views screen at normal and enlarged type and then Hide at normal type. Verify the resulting screens. On the Fold cover, interpret Search by the actual query. The script appends text to any restored query.

The light and dark keyboard sequences include Tab presses beyond the Playlist tabs. Check the focused node on each frame.

The regular demo supplies a WebP cover with initials for each podcast. The separate `fallback/<target>/` run follows the toolbar supplement on the same APK with fresh demo data. The second local server on port 8766 omits the three subscription covers. Inspect the mini and expanded players at the first two queue positions. See `fallback.py`, `fallback.sh` and each folder’s `without-art.py` for setup and actions. The `fallback/` directory identifies missing Artwork only. These emulator-only supplemental frames are excluded from APKsim comparisons and are distinct from the inventory role named `fallback`.

The separate `supplement/<target>/` frames continue F10 on the same running emulators after Settings help. The first script only attempted a toolbar tap in 14 if its label was already present. The second script (`toolbar.py`) returns to the directory, records 18, tries the toolbar action and records 19 and 20. Judge the results from the labels and screenshots.

The phone dark F2 sequence records the Podcast on entry, then deliberately taps Search Episodes, then attempts to dismiss the keyboard. The arrival frame precedes the search tap. Use `matrix.log` alongside these frames. In F10, 04, 04b and 04c capture three points after the Undo command. Judge whether the available actions make sense on each display.

Check `extra.log` before interpreting F6 as a kill. F9 runs independently on a local profile. For F10 check the UI and tree after each input. Confirm any claimed contrast change on the rendered pixels. A settings write alone does not establish a change.

F1 pauses the mini player before taking the expanded still. Inspect the behaviour run for playback during transitions. Look at both pre-scroll and post-scroll frames in the Fold's tabletop probe. Distinguish a demonstrated failure from a step the script did not reach.

Use each emulator profile’s `run-info.txt`, `tests.txt` and action logs. Check the actual window geometry, rotation and process IDs. The `input/` directory holds the capture scripts. The local test reports under `checks/` cover simulated window and hinge changes. Inspect the assertions before giving credit. Check the accessibility names, roles and values in the corresponding trees. Record a clipped node separately from an unnamed action. Count actual misses and check text and non-text contrast on rendered pixels.

Flows were automated without frame timings. XML and PNG were taken sequentially, so timers may advance. Distinguish emulator transitions, static frames, implementation evidence and inference. Mark unobserved checks N/O, including physical hinge feel, live TalkBack, physical performance, timed typing and release footprint where unsupported. Do not infer a successful process kill or window resize just from the command being issued.

## Report

1. After calibration, give the frame, flows, measurements, cross-screen inventory and mismatches. Name the specific images inspected. Distinguish defects, design preferences and evidence gaps.
2. Account for every core checklist ID with verdict, severity where failed, and coverage. You may group passes and give explicit tablet and foldable differences from the full phone checklist. Give totals for each device. Include a verdict and evidence for every applicable Android look and behaviour signal.
3. Give each target its own ten-category grade on the 0–10 scale with evidence, principle, stability by appearance, category caps and holistic Overall last. Show how the limiting category and any caps affect each result. Give each layout independent consideration, including cover and posture changes on the foldable.
4. Rank findings by severity. For each, include target, screen and evidence path, measured problem, checklist ID or principle, likely cause and smallest useful fix. Describe the highest-impact design opportunity for each target and what a better side-by-side result would demonstrate.

Reply with your report path, each target's Overall, Platform fit and coverage, and the most consequential findings and evidence gaps.
