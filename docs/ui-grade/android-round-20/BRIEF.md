# PodList for Android, round 20 · 14 December 2026

Independently grade **Android phone, Android tablet and Android foldable**. Write only your assigned report in this directory. The other reviewers share this checkout. Do not consult their output, other PodList grades, issue records, history, or prior evidence. Do not run builds, launch devices, start sandboxes, delegate or modify the app. The exercise ends with your recommendations.

## Method and calibration

Use the local read-only project `~/Documents/UI_Guidelines` at `05ce726`. Follow the **full audit** and report format in `CRITIQUE.md`. Read its `AGENTS.md`, `README.md`, and these sources.

- `guidelines/rubric.md`, `guidelines/core-checklist.md`, `guidelines/platform-fit.md` including the era, scoring and all Android sections, `guidelines/principles.md`, `guidelines/anti-patterns.md`, `guidelines/color.md` and `guidelines/exemplars.md`
- `examples/gallery/android.md`, `examples/grades/README.md`, `examples/grades/platform-fit/android.md` and its linked Android grades
- `research/android-platform.md` and `research/material-expressive-and-fluent.md`. Use `examples/contrasts.md` and `examples/worked-critique.md` as needed.

Before viewing PodList, open both `examples/screenshots/things/02-project-headings.png` and `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png`. Score each on the seven visual categories as in the calibration section of the grades README. Start your report with these 14 numbers. For the actual audit, compare like tasks and densities with Android examples. Apply Android conventions throughout.

## Frame

PodList lets listeners find Episodes through Views or Library, build Playlists, and control playback. It can run on one device or connect to a private server. Review the native Kotlin and Compose client in `apps/android/app/src/main`. Read `docs/design/android.md` for intent. Respect the owner's three destinations, View terminology, PodList blue and artwork-led players without visible podcast or Episode names. Score their effects, including any accessibility cost, and propose improvements within those choices.

This is the working tree based on `4fd683e0`. All three installs used the **same** debug APK, version 0.1.0, SHA-256 `75ed0a4746e597b8d23418fa01fdd0eebd9ba608843a99aec540005ef5d30da0`. It uses compile SDK 37.2, target API 37, minimum 34, Compose BOM 2026.09.00 and Material 3 1.4.0. All captures ran on Android 16, API 36, Google APIs x86_64, SwiftShader, English, one isolated regular Boat VM per profile. The fixture replays fictional demo data locally with silent media. It cannot establish audio quality, publisher behaviour or production sync reliability.

| Folder | Emulator | Initial display | Android platform signals |
| --- | --- | --- | --- |
| `phone` | Pixel 7 | 1080 × 2400 at 420 dpi | L1–L3, B1–B3 |
| `tablet` | Pixel Tablet | 2560 × 1600 at 320 dpi | Phone plus L4, B4–B6 |
| `fold` | Pixel 9 Pro Fold | 2076 × 2152 at 390 dpi, cover 1080 × 2424 | Phone and tablet plus L5, B7–B8 |

## Evidence

Open `podlist-grading/android-20/` in this checkout. Raw evidence stays local. In each profile use `inventory.tsv` to locate captures. Inspect the actual PNGs for each layout, appearance and transition. Each has a matching UI Automator XML with labels, classes, actions, focus and pixel bounds. Filenames describe the input attempted. Judge the resulting screen. Numbering is local to a folder and gaps can mean an already open detail or an unavailable action.

The frozen set contains 409 PNG and XML pairs. The hashes below identify each profile's local `SHA256SUMS` file, which lists the individual screenshot and tree hashes.

| Profile | Pairs | SHA-256 of manifest |
| --- | ---: | --- |
| phone | 133 | `b46c83391cd8b0d701f79560a6d9df069372d11a6c415cd2aa260709caf50af7` |
| tablet | 135 | `04e60356a7a5d9357ff487e8832c744593177afbfb5371f7b6ab07ffc634b6b5` |
| fold | 141 | `8c7904b8733955724a0b98841d13b6e77b6ba1781a3e55c30d663835d6e26ed7` |

| Folder | What to inspect |
| --- | --- |
| `setup` | Fresh launch, connection form and first populated screen |
| `light` | Default scale. F1 starts playback from a Playlist. F2 opens a podcast, Episode, menu and Add sheet. F3 opens a View and Add sheet. Also Settings and Back. |
| `player` | Light F4 opens Now Playing paused, Sleep and Entries, then returns to the mini player. This separate sequence avoids a moving clock during the still capture. |
| `behaviour` | Playing through rotation or folding, podcast detail through the same transitions, Tab twice, then pointer hover over Play Now and secondary click on an Episode on larger devices |
| `dark`, `large` | Dark at 100% and light at 200% system font scale. F4 then F1–F3 including menu and transport actions. Each destination can retain its place. |
| `editing` | Settings, creation, F5 Search and F6 Playlist draft across a window change and a background/reopen attempt |
| `probes` | Long press and Ctrl+A, scrolling, Playlist tabs, window or cover probes and a separate fresh local profile |
| `lifecycle` | F9 types “Outdoors” into a new Playlist on a fresh local profile. See `lifecycle.log` for process IDs before Home, after the kill request and after reopening. |
| `repeat` | Phone only. F7 selection and F8 Playlist tabs, starting again from the populated fixture. The phone's first two `probes` captures show a restored editor with its keyboard over the attempted taps. Exclude those attempts from navigation verdicts. |

Use `run-info.txt` and `tests.txt` in each profile. Scripts for the initial runs are in `input/{connect,tour,matrix,extras,probes,cap}.py`. The script names describe the capture plan. The original light tour's running timer prevented a stable expanded still. Use `player` and `behaviour` for that step. On the larger layouts `light/33-f2-04-overflow` opens Library's menu. Inspect the other appearances for the Episode menu. On Fold, `behaviour/07-0-book` actually shows a landscape half-open device. Use `fold/probes/01b-half-open` for the repeated podcast shot in verified book orientation. The running player sequence starts flat and covers book, tabletop, closed and reopened. The emulator chose reverse landscape for tabletop and reverse portrait on reopening. Check the logged rotations and display geometry. Fold locks were configured to stay awake. Compare each window at its actual width.

- `matrix.log`, `extra.log` and `probes.log` record actions and results. Check `tablet/probes/11-window-request` against the logged 388 × 690 dp freeform bounds. The PNG includes the whole desktop. See `input/lifecycle.py` and `input/repeat.py` for the additional runs.
- `ledger.csv` estimates text contrast from the most common background and highest-contrast significant foreground pixels. Line box height in dp is an upper bound on type size. Check mixed surfaces, icons, occlusion and suspect ratios against pixels and source.
- `flows.csv` gives labelled bounds and changes in dp by folder and flow. It matches labels by occurrence. Verify identities, especially repeated controls and intended navigation. Different modes are independent runs.
- `controls.csv` indexes interactive and focusable nodes with descendant labels. Inspect XML and Compose semantics for AX-01 across all captures. Distinguish an unnamed action from a labelled group and a clipped node from an undersized target.
- `checks/` holds local unit test results including simulated hinges and window resizing. Inspect the actual assertions in the Android test sources. The instrumented runs exercise UI stability and sheet feedback. Only credit tested behaviour.

Flows were automated without frame timings. XML and PNG were taken sequentially, so timers may advance. Distinguish emulator transitions, static frames, implementation evidence and inference. Mark unobserved checks N/O, including physical hinge feel, live TalkBack, physical performance, timed typing and release footprint where unsupported. Do not infer a successful process kill or window resize just from the command being issued.

## Report

1. After calibration, give the frame, flows, measurements, cross-screen inventory and mismatches. Name the specific images inspected. Distinguish defects, design preferences and evidence gaps.
2. Account for every core checklist ID with verdict, severity where failed, and coverage. You may group passes and give explicit tablet and foldable differences from the full phone checklist. Give totals for each device. Include a verdict and evidence for every applicable Android look and behaviour signal.
3. Give each target its own ten-category grade on the 0–10 scale with evidence, principle, stability by appearance, category caps and holistic Overall last. Show how the limiting category and any caps affect each result. Give each layout independent consideration, including cover and posture changes on the foldable.
4. Rank findings by severity. For each, include target, screen and evidence path, measured problem, checklist ID or principle, likely cause and smallest useful fix. Describe the highest-impact design opportunity for each target and what a better side-by-side result would demonstrate.

Reply with your report path, each target's Overall, Platform fit and coverage, and the most consequential findings and evidence gaps.
