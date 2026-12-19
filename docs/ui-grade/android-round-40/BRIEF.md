# PodList for Android, round 40 · 19 December 2026

Independently grade **Android phone, Android tablet and Android foldable**. Write only your assigned report in this directory. The other reviewers share this checkout. Do not consult their output, other PodList grades, issue records, history, or prior evidence. Do not run builds, launch devices, start sandboxes, delegate or modify the app. The exercise ends with your recommendations.

## Method and calibration

Use the local read-only project `~/Documents/UI_Guidelines` at `0c0e8dd`. Follow the **full audit** and report format in `CRITIQUE.md`. Read its `AGENTS.md`, `README.md`, and these sources.

- `guidelines/rubric.md`, `guidelines/core-checklist.md`, `guidelines/platform-fit.md` including the era, scoring and all Android sections, `guidelines/principles.md`, `guidelines/anti-patterns.md`, `guidelines/color.md` and `guidelines/exemplars.md`
- `examples/gallery/android.md`, `examples/grades/README.md`, `examples/grades/platform-fit/android.md` and its linked Android grades
- `research/android-platform.md` and `research/material-expressive-and-fluent.md`. Read `research/ui-implementation.md`, `research/cross-platform-ui-construction.md` and `research/swiftui-construction.md` for the relevant shared implementation principles. Trace likely responsiveness or stale-state issues through the Compose code, distinguishing implementation risk from observed behaviour. Use `examples/contrasts.md` and `examples/worked-critique.md` as needed.

Ignore any automatic startup context about prior reviews or scores and disclose any such exposure. Before viewing PodList, open both `examples/screenshots/things/02-project-headings.png` and `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png`. Score each on the seven visual categories as in the calibration section of the grades README. Start your report with these 14 numbers. For the actual audit, compare like tasks and densities with Android examples. Apply Android conventions throughout.

## Frame

PodList lets listeners find Episodes through Views or Library, build Playlists, and control playback. It can run on one device or connect to a private server. Use the frozen source snapshot at `podlist-grading/android-40/frozen/` for `apps/android/app/src/main`, the test assertions and `docs/design/android.md`. Paths within that snapshot mirror the checkout. The manifest `podlist-grading/android-40/source.sha256` uses paths relative to the snapshot. Respect the owner's three destinations, View terminology, PodList blue and artwork-led players without visible podcast or Episode names. Score their effects, including any accessibility cost, and propose improvements within those choices.

This is the working tree based on `86a7c561`. All three installs used the **same** debug APK, version 0.1.0, SHA-256 `34de48c0a20bf43e19c5d42f6e9f86d06a1053fe1dba8972354f8538bb3532fa`. It uses compile SDK 37.2, target API 37, minimum 34, Compose BOM 2026.09.00 and Material 3 1.4.0. Platform captures ran on Android 16, API 36, Google APIs x86_64, SwiftShader, English, one isolated regular Boat VM per profile. The fixture replays fictional demo data locally. It serves a single silent MP3 for all Episodes, whose feed metadata varies. See `input/fixture.py` and `input/seed/library.json`. It cannot establish audio quality, publisher behaviour or production sync reliability.

| Folder | Emulator | Initial display | Android platform signals |
| --- | --- | --- | --- |
| `phone` | Pixel 7 | 1080 × 2400 at 420 dpi | L1–L3, B1–B3 |
| `tablet` | Pixel Tablet | 2560 × 1600 at 320 dpi | Phone plus L4, B4–B6 |
| `fold` | Pixel 9 Pro Fold | 2076 × 2152 at 390 dpi, cover 1080 × 2424 | Phone and tablet plus L5, B7–B8 |

## Evidence

The replay server advertises protocol 11. Inspect its Settings in that context. The hover probe on the larger devices takes its PNG first, 550 ms after the pointer command returns. The following UI dump can miss a transient tooltip. Check whether the optional Listening stats tap in `editing` was reached. The separate `settings/<target>/` pass starts on this device with empty data after all other runs. It attempts to inspect enabled audio controls, scroll to Listening stats, then switch appearance and text size. Use the actual frames and `settings.log` to identify the screens reached. Compare the before and after states of the audio controls, using the tree for checked state. The `audio/<target>/` pass continues the same local profile, reopens Settings if needed, and attempts Trim silence and Listening stats. Inspect `audio.log` alongside those images. The list can return already scrolled past Trim silence. A separate `trim/<target>/` pass starts on a fresh standalone profile, opens Trim silence and chooses Gentle, scrolls away, then sends Ctrl+Z and Ctrl+Shift+Z. Check whether the affected control returns and shows the right value. Compare the sheet, heading, description and selected value. The additional `reveal/<target>/` pairs continue the Trim pass, scrolling farther before each shortcut. Inspect visibility and values before and after each action. Starting from the last restored state, the probe attempts two consecutive taps on Normalize volume and Mono audio using the same tree, followed by two Undos and two Redos. Verify actual values, scrolling and history. The taps are sequential injected inputs, with no claim about elapsed time or concurrency. The final steps attempt to toggle Resume with context and assign Star to Swipe right and Play to Swipe left, sending Undo and Redo after each change. Compare the values, controls, scroll positions and feedback with the preceding frames. Check the frames and log to confirm which steps were reached. These screenshots do not demonstrate playback quality or a server upgrade.

Use the raw test results in each target’s `tests.txt`. Verify each posture, orientation and focus transition against its logs and actual screen contents.

Open `podlist-grading/android-40/` in this checkout. Raw evidence stays local. Use the shared `inventory.tsv` to locate captures. Inspect the actual PNGs for each layout, appearance and transition. Each emulator frame has a matching UI Automator XML with labels, classes, actions, focus and pixel bounds. Filenames describe the input attempted. Judge the resulting screen. Numbering is local to a folder and gaps can mean an already open detail or an unavailable action.

Use the index to distinguish the two runtimes. Each target also has a flat Android 17 API 37 APKsim run on a shared small Boat VM, with the identical APK and fictional replay inputs. Its PNGs are paired with Compose JSON. Open actual images in each appearance and for each flow. Disclose how many images you reviewed and any reliance on trees alone.

The frozen set contains 932 image and tree pairs. Each digest identifies the manifest itself. Paths within each manifest are relative to its directory.

| Manifest | Pairs | SHA-256 |
| --- | ---: | --- |
| `sim/SHA256SUMS` | 177 | `12514b0cbe9ecda1a46ed5cb445eedd6e38162eb434ec0fd49aa9089e148d140` |
| `phone/SHA256SUMS` | 181 | `f8946825e178f9c8a252ca7153c7246b6b5aaa3064beca0ce59809dd71bb484c` |
| `tablet/SHA256SUMS` | 177 | `103a3f25ddc97c0468ca0718ecbed58ff657f71f2137a2f17e2a323297a5b486` |
| `fold/SHA256SUMS` | 191 | `8c8ad3db884ad84cde085ce54e872cab3f1991db00e118dc8e30cc810532ac14` |
| `supplement/fold/SHA256SUMS` | 3 | `1e5505b201acfbcef8f6ccf31cf6a4c4d7d18e57f9363222c0ab15858444aaca` |
| `supplement/phone/SHA256SUMS` | 3 | `c3a3089b8e58b94c4c633a80ad79785ee46dda49cdac89b251ac77a83c20c557` |
| `supplement/tablet/SHA256SUMS` | 3 | `b223dd2bce966c1a35b7d46d06dba84c3e65f2bcce03c123518a157cbbb820be` |
| `fallback/fold/SHA256SUMS` | 22 | `8f797782f7f085d1275a701b9fe741620606e76f2a0212fbc176784e27d52b96` |
| `fallback/phone/SHA256SUMS` | 23 | `f38ae649dda24efa34cb386c0847f0a0ec6c591690c3dc3f4858d45da2545996` |
| `fallback/tablet/SHA256SUMS` | 19 | `c11ecdbb16b72204fd3e7383e3b508bfc96efb11d4c97d1f5930c30c8a07b4a0` |
| `settings/fold/SHA256SUMS` | 12 | `b0af82e07568092719665d5cc822aa411c1d0aeccf4927c65ceb68147d507c90` |
| `settings/phone/SHA256SUMS` | 12 | `173fd9e3237fefd72088db8117b2f854ff7b00119fcf23c3169d3b8b53fea9c1` |
| `settings/tablet/SHA256SUMS` | 12 | `655c96707a0cec7fc568f1fd253fffd822cd1d03f923c48e57fbe5429dcc79df` |
| `audio/fold/SHA256SUMS` | 6 | `ea5092bc99ba524c0f413a17abcdc08d409983569703d7bf3062ba3c29f4463f` |
| `audio/phone/SHA256SUMS` | 7 | `9faecc118b9f2ce5bb8ce17d3bec2070db2f539a85171f345904fe806e810a87` |
| `audio/tablet/SHA256SUMS` | 6 | `527d808aa46f53e4069e193472f18e36ced89c5fa0be7c7df27ac7e7c9a56dc0` |
| `trim/fold/SHA256SUMS` | 6 | `b7414eeb37484faa75a175b35122bcd803d63f20dae5af15d529f4a454beec21` |
| `trim/phone/SHA256SUMS` | 6 | `d5955d66fa3967a809815377dfe866eb3086b531a89046b9cda31ce5dbda34cf` |
| `trim/tablet/SHA256SUMS` | 6 | `9ca4c80485225f651e31144d428cd41b4a6e9f91783880ae8645335d540171bd` |
| `reveal/fold/SHA256SUMS` | 20 | `e892099bc719535a73f72567cea2af36a09166b8d59ff4e6f01a7fb9b3a22f46` |
| `reveal/phone/SHA256SUMS` | 20 | `c567a429d587ab48e662eb200b7706bf6ef079902604afd4e9022829432f9dec` |
| `reveal/tablet/SHA256SUMS` | 20 | `851fee2747248cedee2d48ea60a8b85bc00067a052ad903125e8ce7bc57ce000` |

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


On the local profile, probes/20, 20a and 20b attempt the initial Views screen at normal and enlarged type and then Hide at normal type. On phone the script also attempts Add podcasts at 200% both before and after hiding the guide, then returns. Verify the resulting screens. On the Fold cover, interpret Search by the actual query. The probe types “quiet” without clearing the field.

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
