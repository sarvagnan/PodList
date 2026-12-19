# PodList for Android, round 36 · 18 December 2026

Independently grade **Android phone, Android tablet and Android foldable**. Write only your assigned report in this directory. The other reviewers share this checkout. Do not consult their output, other PodList grades, issue records, history, or prior evidence. Do not run builds, launch devices, start sandboxes, delegate or modify the app. The exercise ends with your recommendations.

## Method and calibration

Use the local read-only project `~/Documents/UI_Guidelines` at `3c214b3`. Follow the **full audit** and report format in `CRITIQUE.md`. Read its `AGENTS.md`, `README.md`, and these sources.

- `guidelines/rubric.md`, `guidelines/core-checklist.md`, `guidelines/platform-fit.md` including the era, scoring and all Android sections, `guidelines/principles.md`, `guidelines/anti-patterns.md`, `guidelines/color.md` and `guidelines/exemplars.md`
- `examples/gallery/android.md`, `examples/grades/README.md`, `examples/grades/platform-fit/android.md` and its linked Android grades
- `research/android-platform.md` and `research/material-expressive-and-fluent.md`. Read `research/ui-implementation.md`, `research/cross-platform-ui-construction.md` and `research/swiftui-construction.md` for the relevant shared implementation principles. Trace likely responsiveness or stale-state issues through the Compose code, distinguishing implementation risk from observed behaviour. Use `examples/contrasts.md` and `examples/worked-critique.md` as needed.

Ignore any automatic startup context about prior reviews or scores and disclose any such exposure. Before viewing PodList, open both `examples/screenshots/things/02-project-headings.png` and `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png`. Score each on the seven visual categories as in the calibration section of the grades README. Start your report with these 14 numbers. For the actual audit, compare like tasks and densities with Android examples. Apply Android conventions throughout.

## Frame

PodList lets listeners find Episodes through Views or Library, build Playlists, and control playback. It can run on one device or connect to a private server. Use the frozen source snapshot at `podlist-grading/android-36/frozen/` for `apps/android/app/src/main`, the test assertions and `docs/design/android.md`. Paths within that snapshot mirror the checkout. The manifest `podlist-grading/android-36/source.sha256` uses paths relative to the snapshot. Respect the owner's three destinations, View terminology, PodList blue and artwork-led players without visible podcast or Episode names. Score their effects, including any accessibility cost, and propose improvements within those choices.

This is the working tree based on `86a7c561`. All three installs used the **same** debug APK, version 0.1.0, SHA-256 `41d1d09145680391ad74a87f4678805e3b159ff65ee9bfdd4d8c380fd84640ef`. It uses compile SDK 37.2, target API 37, minimum 34, Compose BOM 2026.09.00 and Material 3 1.4.0. Platform captures ran on Android 16, API 36, Google APIs x86_64, SwiftShader, English, one isolated regular Boat VM per profile. The fixture replays fictional demo data locally. It serves a single silent MP3 for all Episodes, whose feed metadata varies. See `input/fixture.py` and `input/seed/library.json`. It cannot establish audio quality, publisher behaviour or production sync reliability.

| Folder | Emulator | Initial display | Android platform signals |
| --- | --- | --- | --- |
| `phone` | Pixel 7 | 1080 × 2400 at 420 dpi | L1–L3, B1–B3 |
| `tablet` | Pixel Tablet | 2560 × 1600 at 320 dpi | Phone plus L4, B4–B6 |
| `fold` | Pixel 9 Pro Fold | 2076 × 2152 at 390 dpi, cover 1080 × 2424 | Phone and tablet plus L5, B7–B8 |

## Evidence

The replay server advertises protocol 11. Inspect its Settings in that context. The optional Listening stats tap in `editing` was unreachable on the initial viewport. The separate `settings/<target>/` pass starts on this device with empty data after all other runs. It attempts to inspect enabled audio controls, scroll to Listening stats, then switch appearance and text size. Use the actual frames and `settings.log` to identify the screens reached. Volume boost is a toggle. The script expected a sheet on that tap and could send Back to Views. The `audio/<target>/` pass continues the same local profile, reopens Settings if needed, and attempts Trim silence and Listening stats. Inspect `audio.log` alongside those images. These screenshots do not demonstrate playback quality or a server upgrade.

Use the raw test results in each target’s `tests.txt`. The download helper checked for the old six-test count and printed a false negative in the local receive log. The three raw instrumentation results each report nine successful tests. Setup retried moving layouts. The Fold sometimes reported rotation 3 before settling, so check its posture and window from the evidence.


Open `podlist-grading/android-36/` in this checkout. Raw evidence stays local. Use the shared `inventory.tsv` to locate captures. Inspect the actual PNGs for each layout, appearance and transition. Each emulator frame has a matching UI Automator XML with labels, classes, actions, focus and pixel bounds. Filenames describe the input attempted. Judge the resulting screen. Numbering is local to a folder and gaps can mean an already open detail or an unavailable action.

Use the index to distinguish the two runtimes. Each target also has a flat Android 17 API 37 APKsim run on a shared small Boat VM, with the identical APK and fictional replay inputs. Its PNGs are paired with Compose JSON. Open actual images in each appearance and for each flow. Disclose how many images you reviewed and any reliance on trees alone.

SHA-256 for `inventory.tsv` is `aadb0755a8a55dbf5db69161621830b00395d27d6b394a8c462cf43b067d46de`, `source.sha256` is `8f007c8d159f8761d98d15296ab1e090b37860084b23564ef87c6737e8c4337b`.

The frozen set contains 832 image and tree pairs. Each digest identifies the manifest itself. Paths within each manifest are relative to its directory.

| Manifest | Pairs | SHA-256 |
| --- | ---: | --- |
| `sim/SHA256SUMS` | 177 | `5319ca50d5313a1140831a3ad443a5704ba857a415a587b71c6e2c4de3e34614` |
| `phone/SHA256SUMS` | 179 | `eddda9f271e8bd6e66da205993ac8c88f079c20601a6639dac2d0e88dfece1ef` |
| `tablet/SHA256SUMS` | 175 | `1ffad157a92add7c31991b98b65c7127e8f7df9331a05df6a4f3d00ad52376ff` |
| `fold/SHA256SUMS` | 189 | `6f7ad8367192de1498843b259ce73ea813560f4a258246eaa76e067708b9be6f` |
| `supplement/fold/SHA256SUMS` | 3 | `204878066b8a5c754c127f4fc6cc45c6e745ba978c9a3cc08e1f6f411645bf92` |
| `supplement/phone/SHA256SUMS` | 3 | `c0763ffa9c27a7dd9d77263f8b79bc99d84f76e729e95e71e5be2ddc79c5a51c` |
| `supplement/tablet/SHA256SUMS` | 3 | `1aae753fb77fd530ca1e17aaf66ac83a6f8a2276d9ab051825c926b9b1e6681a` |
| `fallback/fold/SHA256SUMS` | 22 | `03982bb42bbcec935d345a764f84b7ea0ab1a95761467d60d6e4283d81ecc2f5` |
| `fallback/phone/SHA256SUMS` | 23 | `831029643d8d97436de5188e8b8a188662b452a7ac939d233883854fa4458e4a` |
| `fallback/tablet/SHA256SUMS` | 19 | `d8362db3903c81f5f2a13392117baf1e829ea0fb6af3967ee3f867f06a977244` |
| `settings/fold/SHA256SUMS` | 5 | `f6cde01eafd06c6850864782f8d04933b7ff5b8cc101df00496724173a830cba` |
| `settings/phone/SHA256SUMS` | 5 | `1f2d2f017b469e0d430122b38c0f4ff9cb901dd6ac22a330c28e4b5dc7360210` |
| `settings/tablet/SHA256SUMS` | 5 | `6b99eba057cf44e6d047e6378f1f55a87f0f8c9ac9d598c372a4617227066228` |
| `audio/fold/SHA256SUMS` | 8 | `7426b345e4f20bbb806b13b379cfa09b97c2786d14fbfbf1ab6ef3d9f490d869` |
| `audio/phone/SHA256SUMS` | 8 | `9f89ec5a450850fc52e6e431dc2e0ac18f424b5c0ce9107f915784bb08437f23` |
| `audio/tablet/SHA256SUMS` | 8 | `3a955eaa44393e6a9cb761e363284e46aceb90d3263f311b9965513b67fadb06` |

- Judge settled app content at 100% in light and dark from APKsim rows marked `visual`. Judge Android system edges, gesture clearance, keyboard, focus, actual input, large text, state recovery, window resizing and all fold transitions only from emulator images and XML. Simulated bars obscure the bottom of the frame. The simulated unfolded display has no hinge.
- Compare each `reference` with its counterpart. The named rectangle measurements are in `comparison.tsv`. When an anchor is missing or differs by more than 2dp the entire target, appearance and flow uses emulator `fallback` frames. Ignore corresponding `diagnostic` images for scores. If you find any other material discrepancy, use the complete corresponding emulator sequence and explain why. Keep before and after steps on one runtime. Do not score both copies.
- APKsim uses in-app appearance changes, which can show Undo. The emulator uses the system switch. Playback position and the clock can differ. Inspect labels, actual contents and logged outcomes before drawing conclusions from scripted step names.

| Folder | What to inspect |
| --- | --- |
| `setup` | Fresh launch, connection form and first populated screen |
| `light` | Default scale. F1 starts playback from a Playlist. F2 opens a podcast, Episode and Add sheet from both detail and row. F3 opens a View and Add sheet. Also Settings and Back. |
| `player` | Light F4 opens Now Playing paused, Sleep and Entries, attempts to open and dismiss the Playlist switcher, then returns to the mini player. This separate sequence avoids a moving clock during the still capture. |
| `behaviour` | Playing through rotation or folding, podcast detail through the same transitions, Tab twice, then pointer hover over Play now and secondary click on an Episode on larger devices |
| `dark`, `large` | Dark at 100% and light at 200% system font scale. F4 then F1–F3 including menu and transport actions. Each destination can retain its place. |
| `editing` | Settings, creation, F5 Search and F6 Playlist draft across a window change and a background/reopen attempt |
| `probes` | Long press and Ctrl+A, scrolling, Playlist tabs, window or cover probes including dark, enlarged text and Search attempts on the cover and a separate fresh local profile |
| `lifecycle` | F9 types “Outdoors” into a new Playlist on a fresh local profile. See `lifecycle.log` for process IDs before Home, after the kill request and after reopening. |
| `feedback` | F10 attempts duplicate-name validation and correction on the restored local draft, submission, Ctrl+Z, Ctrl+Shift+Z, a system contrast change and Tab, Tab, Shift+Tab. Later probes attempt dark and enlarged keyboard traversal, another Undo, the toolbar action after a delay and Settings help. See `feedback.log`. |


On the local profile, probes/20, 20a and 20b attempt the initial Views screen at normal and enlarged type and then Hide at normal type. On phone the script also attempts Add podcasts at 200% both before and after hiding the guide, then returns. Verify the resulting screens. On the Fold cover, interpret Search by the actual query. The script appends text to any restored query.

The light and dark keyboard sequences include Tab presses beyond the Playlist tabs. Check the focused node on each frame.

The regular demo supplies a WebP cover with initials for each podcast. The separate `fallback/<target>/` run follows the toolbar supplement with fresh data from a second server on port 8766 that omits all covers. Inspect the first two Entries in both player sizes. A temporary marker injects HTTP 503 on the second server during a Home and resume cycle (2a, 2b and 2c). Check `no-cover-server.log` and `fallback.log` alongside the screens. The script then tries Ctrl+P twice and Ctrl+F, sends the R key and Delete without tapping the field, dismisses any visible keyboard, adds the first search result via Play next, inspects Entries and tries switching to Commute. Check the outcome of each step independently. The phone then starts another standalone profile, hides the guide and tries Add podcasts at 200% with successive Back events. The log records keyboard visibility after opening Entries and switching Playlists. The Fold run also tries collapsing, reopening and entering Entries again.

The separate `supplement/<target>/` frames continue F10 on the same running emulators after Settings help. The first script only attempted a toolbar tap in 14 if its label was already present. The second script (`toolbar.py`) returns to the directory, records 18, tries the toolbar action and records 19 and 20. Judge the results from the labels and screenshots.

The phone dark F2 sequence records the Podcast on entry, then deliberately taps Search Episodes, then attempts to dismiss the keyboard. The arrival frame precedes the search tap. Use `matrix.log` alongside these frames. In F10, 04, 04b and 04c capture three points after the Undo command. Judge whether the available actions make sense on each display.

Check `extra.log` before interpreting F6 as a kill. F9 runs independently on a local profile. For F10 check the UI and tree after each input. Confirm any claimed contrast change on the rendered pixels. A settings write alone does not establish a change.

F1 pauses the mini player before taking the expanded still. Inspect the behaviour run for playback during transitions. Look at both pre-scroll and post-scroll frames in the Fold's tabletop probe. Distinguish a demonstrated failure from a step the script did not reach.


Use each emulator profile’s `run-info.txt`, `tests.txt` and action logs. Check the actual window geometry, rotation and process IDs. The `input/` directory holds the capture scripts. The instrumented performance experiment in another directory used a different binary and is excluded. The local test reports under `checks/` cover simulated window and hinge changes. Inspect the assertions before giving credit. Check the accessibility names, roles and values in the corresponding trees. Record a clipped node separately from an unnamed action. Count actual misses and check text and non-text contrast on rendered pixels.

Flows were automated without frame timings. XML and PNG were taken sequentially, so timers may advance. Distinguish emulator transitions, static frames, implementation evidence and inference. Mark unobserved checks N/O, including physical hinge feel, live TalkBack, physical performance, timed typing and release footprint where unsupported. Do not infer a successful process kill or window resize just from the command being issued.

## Report

1. After calibration, give the frame, flows, measurements, cross-screen inventory and mismatches. Name the specific images inspected. Distinguish defects, design preferences and evidence gaps.
2. Account for every core checklist ID with verdict, severity where failed, and coverage. You may group passes and give explicit tablet and foldable differences from the full phone checklist. Give totals for each device. Include a verdict and evidence for every applicable Android look and behaviour signal.
3. Give each target its own ten-category grade on the 0–10 scale with evidence, principle, stability by appearance, category caps and holistic Overall last. Show how the limiting category and any caps affect each result. Give each layout independent consideration, including cover and posture changes on the foldable.
4. Rank findings by severity. For each, include target, screen and evidence path, measured problem, checklist ID or principle, likely cause and smallest useful fix. Describe the highest-impact design opportunity for each target and what a better side-by-side result would demonstrate.

Reply with your report path, each target's Overall, Platform fit and coverage, and the most consequential findings and evidence gaps.
