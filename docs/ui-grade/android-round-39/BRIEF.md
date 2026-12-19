# PodList for Android, round 39 · 19 December 2026

Independently grade **Android phone, Android tablet and Android foldable**. Write only your assigned report in this directory. The other reviewers share this checkout. Do not consult their output, other PodList grades, issue records, history, or prior evidence. Do not run builds, launch devices, start sandboxes, delegate or modify the app. The exercise ends with your recommendations.

## Method and calibration

Use the local read-only project `~/Documents/UI_Guidelines` at `0c0e8dd`. Follow the **full audit** and report format in `CRITIQUE.md`. Read its `AGENTS.md`, `README.md`, and these sources.

- `guidelines/rubric.md`, `guidelines/core-checklist.md`, `guidelines/platform-fit.md` including the era, scoring and all Android sections, `guidelines/principles.md`, `guidelines/anti-patterns.md`, `guidelines/color.md` and `guidelines/exemplars.md`
- `examples/gallery/android.md`, `examples/grades/README.md`, `examples/grades/platform-fit/android.md` and its linked Android grades
- `research/android-platform.md` and `research/material-expressive-and-fluent.md`. Read `research/ui-implementation.md`, `research/cross-platform-ui-construction.md` and `research/swiftui-construction.md` for the relevant shared implementation principles. Trace likely responsiveness or stale-state issues through the Compose code, distinguishing implementation risk from observed behaviour. Use `examples/contrasts.md` and `examples/worked-critique.md` as needed.

Ignore any automatic startup context about prior reviews or scores and disclose any such exposure. Before viewing PodList, open both `examples/screenshots/things/02-project-headings.png` and `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png`. Score each on the seven visual categories as in the calibration section of the grades README. Start your report with these 14 numbers. For the actual audit, compare like tasks and densities with Android examples. Apply Android conventions throughout.

## Frame

PodList lets listeners find Episodes through Views or Library, build Playlists, and control playback. It can run on one device or connect to a private server. Use the frozen source snapshot at `podlist-grading/android-39/frozen/` for `apps/android/app/src/main`, the test assertions and `docs/design/android.md`. Paths within that snapshot mirror the checkout. The manifest `podlist-grading/android-39/source.sha256` uses paths relative to the snapshot. Respect the owner's three destinations, View terminology, PodList blue and artwork-led players without visible podcast or Episode names. Score their effects, including any accessibility cost, and propose improvements within those choices.

This is the working tree based on `86a7c561`. All three installs used the **same** debug APK, version 0.1.0, SHA-256 `4f9b69084efc1e03316b15a80c53337e5d0643f32a6e29003a1b4fe73327d39e`. It uses compile SDK 37.2, target API 37, minimum 34, Compose BOM 2026.09.00 and Material 3 1.4.0. Platform captures ran on Android 16, API 36, Google APIs x86_64, SwiftShader, English, one isolated regular Boat VM per profile. The fixture replays fictional demo data locally. It serves a single silent MP3 for all Episodes, whose feed metadata varies. See `input/fixture.py` and `input/seed/library.json`. It cannot establish audio quality, publisher behaviour or production sync reliability.

| Folder | Emulator | Initial display | Android platform signals |
| --- | --- | --- | --- |
| `phone` | Pixel 7 | 1080 × 2400 at 420 dpi | L1–L3, B1–B3 |
| `tablet` | Pixel Tablet | 2560 × 1600 at 320 dpi | Phone plus L4, B4–B6 |
| `fold` | Pixel 9 Pro Fold | 2076 × 2152 at 390 dpi, cover 1080 × 2424 | Phone and tablet plus L5, B7–B8 |

## Evidence

The replay server advertises protocol 11. Inspect its Settings in that context. The hover probe on the larger devices takes its PNG first, 550 ms after the pointer command returns. The following UI dump can miss a transient tooltip. Check whether the optional Listening stats tap in `editing` was reached. The separate `settings/<target>/` pass starts on this device with empty data after all other runs. It attempts to inspect enabled audio controls, scroll to Listening stats, then switch appearance and text size. Use the actual frames and `settings.log` to identify the screens reached. Compare the before and after states of the audio controls, using the tree for checked state. The `audio/<target>/` pass continues the same local profile, reopens Settings if needed, and attempts Trim silence and Listening stats. Inspect `audio.log` alongside those images. The list can return already scrolled past Trim silence. A separate `trim/<target>/` pass starts on a fresh standalone profile, opens Trim silence and chooses Gentle, scrolls away, then sends Ctrl+Z and Ctrl+Shift+Z. Check whether the affected control returns and shows the right value. Compare the sheet, heading, description and selected value. The additional `reveal/<target>/` pairs continue the Trim pass, scrolling farther before each shortcut. Inspect visibility and values before and after each action. Starting from the last restored state, the probe attempts two consecutive taps on Normalize volume and Mono audio using the same tree, followed by two Undos and two Redos. Verify actual values, scrolling and history. The taps are sequential injected inputs, with no claim about elapsed time or concurrency. The final steps attempt to change Swipe right to Star, inspect the picker and press Done. Check the frames and log to confirm which steps were reached. These screenshots do not demonstrate playback quality or a server upgrade.

Use the raw test results in each target’s `tests.txt` and `retest/<target>.txt`. The initial run had two failed assertions per target in the regular and enlarged platform player tile checks. Those assertions looked for exactly “Episode” with a fixture whose duration is 1800 seconds. The test-only follow-up after capture keeps the original app installed and checks for the localized duration-bearing label. Inspect `retest/assertion.diff`, `retest/UiStabilityTest.kt`, the installed app hashes and both runs before drawing conclusions. The frozen source preserves the initial assertion. The supplemental test sources and logs are separately hashed in `retest/SHA256SUMS` (manifest SHA-256 `9fe8ef7bebe79255b6531484a0b351b684797f5dba23debf5d6addbd54ab7d8d`). Verify each posture, orientation and focus transition against its logs and actual screen contents.

Open `podlist-grading/android-39/` in this checkout. Raw evidence stays local. Use the shared `inventory.tsv` to locate captures. Inspect the actual PNGs for each layout, appearance and transition. Each emulator frame has a matching UI Automator XML with labels, classes, actions, focus and pixel bounds. Filenames describe the input attempted. Judge the resulting screen. Numbering is local to a folder and gaps can mean an already open detail or an unavailable action.

Use the index to distinguish the two runtimes. Each target also has a flat Android 17 API 37 APKsim run on a shared small Boat VM, with the identical APK and fictional replay inputs. Its PNGs are paired with Compose JSON. Open actual images in each appearance and for each flow. Disclose how many images you reviewed and any reliance on trees alone.

The frozen set contains 910 image and tree pairs. Each digest identifies the manifest itself. Paths within each manifest are relative to its directory.

| Manifest | Pairs | SHA-256 |
| --- | ---: | --- |
| `sim/SHA256SUMS` | 177 | `dbd034dd275f9d809a6344d7c0acd958137d4955a559f389f35ed163a548893d` |
| `phone/SHA256SUMS` | 181 | `72a6ba0fed3f204c32b02088e82a3d9e8d7bd91efce95fa16c9e50a1bc96f32e` |
| `tablet/SHA256SUMS` | 177 | `fc919c88a4c0e0632960f9645046607061c1e70903770d89fd16c157e854648f` |
| `fold/SHA256SUMS` | 191 | `cdb787e21f32586d3fabf1db9228c632a2fddf5fb3fcddc18e2667a4404fab4f` |
| `supplement/fold/SHA256SUMS` | 3 | `cb0a148aac93a76714a3675ad246868892642251e8b1198616cfa0385834d2fe` |
| `supplement/phone/SHA256SUMS` | 3 | `d12f48d150896f7b935c16a59667d3c6a5dd6dd1a005be197937fb69e1b1793b` |
| `supplement/tablet/SHA256SUMS` | 3 | `1a4c8bdcb9cbf0eab77045b12defd419566b5f551683039ea81126acfdcbaed1` |
| `fallback/fold/SHA256SUMS` | 22 | `fd09b7b27146fb2a7d0624f6cafe4c0521ab37a901305ec045b10500ac5fda5e` |
| `fallback/phone/SHA256SUMS` | 23 | `dd86c9f8e98bf7138d31898d7dbf42bee679c621450d87a8ca226b3c255ccb48` |
| `fallback/tablet/SHA256SUMS` | 19 | `a1d5cf321db3f8a179d649e06b7baa2b1cff57863f2f56f0379964a980787cf7` |
| `settings/fold/SHA256SUMS` | 12 | `290f80647b9daa7ac9872e751b961306cefce70f2e7f11da8c97c4c4f715ff83` |
| `settings/phone/SHA256SUMS` | 12 | `58610cd579b992ee592532aeb128357253aefe4acc21b03587913cfba57ddfa4` |
| `settings/tablet/SHA256SUMS` | 12 | `343c5de0d1a3d962e3636aec5042e44d3d32d89307f1748a86f783d6b07cc546` |
| `audio/fold/SHA256SUMS` | 7 | `f698fa6d478ca155842a29186dbca93cdf1d8f7362d294254ded552ba54aac69` |
| `audio/phone/SHA256SUMS` | 7 | `1c7436593560611e8d39d7f0ca40d27d6256d13571fdddba0f0b2432c9163b62` |
| `audio/tablet/SHA256SUMS` | 7 | `539cf28d881df6d4c90ca49383a52343024e77d67781f6b9337d70193a8a70d8` |
| `trim/fold/SHA256SUMS` | 6 | `b2a0719adb0bf37b372779e320b99737f74ef7db2e5d8706ceb36f1b3a77cc94` |
| `trim/phone/SHA256SUMS` | 6 | `c71854a71925b3983efb6e6e339ac37aaa0f7dc8d50c002c7778289c2d5157c8` |
| `trim/tablet/SHA256SUMS` | 6 | `ebe6c7a5f7eb42f7e67bb2d4de05071e09127405a19ea50999b2f43abd08ffc6` |
| `reveal/fold/SHA256SUMS` | 12 | `60203fe3b91328c46b3ae71f4cd6ecb92c94ff061451c75686e6ded3aa994c7a` |
| `reveal/phone/SHA256SUMS` | 12 | `4e65bf1dd82ccf293085ba30fb3cc6051f56ca958effbd1e4caed7f8ab41dfed` |
| `reveal/tablet/SHA256SUMS` | 12 | `58e721507e27fe60b117587cf56b8d5727006d53096f2358b1b1d0902dc78187` |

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
