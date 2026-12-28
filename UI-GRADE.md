# UI grade log

PodList uses the full audit in `~/Documents/UI_Guidelines/CRITIQUE.md`. Each native client has its own platform criteria. The original web grades cover the Android-first PWA and its Electron wrapper.

**Goal:** 9.0 overall (set by the owner, 7 Nov). Work through the checklist failures in the guide's order: blockers, then majors in the lowest-scoring category, then the lowest category, re-grading with a fresh agent after each batch.

**Web design decisions** (8 November, clarified 12 November). Grade the owner's choices and preserve them when proposing changes. Variant A gives Views and Playlists equal halves and uses lists throughout. The typefaces are Inter and Space Grotesk, with blue primary `#2b50c8` and a dark player bar. Unsubscribe asks for confirmation and supports Undo. Playlist Entries have a side panel for the open Episode or current Entry, as in Views. Library, Trash and other lists stop at a reading width. “Rewind to here” appears on hover or focus and stays visible on touch. The web grades cover light appearance because the web dark theme was still undesigned.

## Android tablets and foldables — 14 December 2026

The [adaptive layout](docs/design/android.md#window-size-and-folds) passed 22 Android layout tests, including simulated book and tabletop hinges and live window resizing. The Pixel Tablet and Pixel 9 Pro Fold emulators (API 35) passed the Playlist navigation and playback smoke test against a disposable server. Five additional UI stability and sheet feedback tests passed on the tablet.

## Android follow-up checks · 19 December 2026

After round 41, debug APK `3829d167801f` passed 679 JVM tests and nine instrumentation tests on each of the three Boat emulators. The 131 targeted screenshot and tree pairs cover the revised layouts and feedback. These checks carry no independent scores. The round 41 scores below apply to the frozen APK listed there.

- At 200% text, the phone Podcast page showed three complete Episodes and the flat Fold gave the open Playlist the full reading column. The phone landscape and Fold tabletop Episode buttons kept the date and duration together. Player identification stayed unchanged.
- Settings feedback appeared in the edited pane. Mono audio, Resume with context and both swipe settings kept their positions through change, Undo and Redo on each device. The rendered dark snackbar action measured 5.27:1 at normal contrast and 10.11:1 at high contrast on all three.
- In a simulated HTTP 503 outage with background playback, the phone retried after 62.6 and 132.0 seconds. Returning to the foreground triggered another attempt within about two seconds. The transient Try again action was absent by then. After the server recovered, Settings → Server → Retry sync cleared the error and push, pull and Library requests succeeded. Battery impact remains unmeasured.

## Android round 41 · phone, tablet and foldable · 19 December 2026

**Android UI milestone passed.** [Astra](docs/ui-grade/android-round-41/astra.md), [Opus](docs/ui-grade/android-round-41/opus.md) and [Neon](docs/ui-grade/android-round-41/neon.md) each scored phone, tablet and foldable strictly above 8.0 Overall on the same build. All nine scores cleared the threshold, with a minimum of 8.2. No reviewer reported a confirmed checklist failure or a score cap.

[Round 41 brief](docs/ui-grade/android-round-41/BRIEF.md) · APK `1dc398671669` · 282 verified source files · UI_Guidelines `0c0e8dd`. Coverage counts observed checks over applicable checks. Unobserved checks remain open evidence gaps.

| Reviewer | Target | Overall | Platform fit | Coverage |
|---|---|---:|---:|---:|
| Astra | Phone | 8.4 | 8.8 | 49/75 |
| Astra | Tablet | 8.5 | 8.9 | 50/76 |
| Astra | Foldable | 8.5 | 9.0 | 50/76 |
| Opus | Phone | 8.2 | 8.5 | 52/71 |
| Opus | Tablet | 8.3 | 8.6 | 56/74 |
| Opus | Foldable | 8.3 | 8.7 | 56/74 |
| Neon | Phone | 8.4 | 8.5 | 47/70 |
| Neon | Tablet | 8.4 | 8.4 | 49/72 |
| Neon | Foldable | 8.5 | 8.6 | 49/72 |

Astra found no confirmed checklist failures. The tablet confirmation in `reveal/tablet/14-selected` covers the next setting’s value while leaving the changed setting and Undo visible. Other opportunities include distinguishing Episodes from the same show in the mini player and giving the Fold’s detail pane more room at 200% text.

Opus rated Clarity 7.6 on all three targets. All three reviewers raised Episode recognition. The owner’s artwork-led design still excludes player titles. Opus also flagged focus styling, repeated server-update copy and the tablet Sleep sheet touching the right edge, visible in `tablet/light/15-f1-06-sleep`.

Neon confirmed the light-theme contrast change, draft recovery after process death, tablet resize and Fold continuity. In `phone/behaviour/03-rotated` and `fold/behaviour/03-1-tabletop` the Episode action leaves a separator at the end of the first line and the duration alone below it. Both captures confirm this at normal text size. Neon also flagged the distance between Settings edits and Undo on wide screens. The hover tooltip remains unverified after a 550 ms probe. The fixed sync interval warrants measurement under `pod-apx.4.113`.

**Contrast verification.** Opus reported that only the clock changed. Comparing the original RGB pixels in `feedback/06-normal`, `07-contrast-requested` and `08-normal-restored` on each target confirms Astra’s observation. Excluding the top 150 and bottom 120 pixels, primary blue changed from `#2b50c8` to `#002781` and secondary text from `#46464f` to `#1b1b21`. All three cropped images returned exactly to baseline. This verifies the captured light theme. The independent scores stand as submitted.

The expanded phone player clears the camera cutout in four captured states. At 200% text the Episode date and duration share their own line. Wide previews identify the Playlist, and Settings shows the value Undo or Redo will apply. Single-choice sheets close on selection and offer Cancel. The player keeps its artwork-led design.

Boat returned 932 screenshot and tree pairs across 22 verified manifests, including 177 APKsim pairs and 755 emulator pairs. The 93 comparison anchors matched within 0.41 dp. All 144 targeted checks passed. Each emulator passed nine instrumentation tests. The build passed 674 JVM tests and 11 capture verifier tests. Lint reported 45 warnings and no errors. Physical hinge use, live TalkBack and device latency remain unverified.

## Android round 40 · phone, tablet and foldable · 19 December 2026

[Round 40 brief](docs/ui-grade/android-round-40/BRIEF.md) · APK `34de48c0a20b` · 280 verified source files. [Astra](docs/ui-grade/android-round-40/astra.md) cleared all three targets. [Opus](docs/ui-grade/android-round-40/opus.md) scored all three below the threshold. [Neon](docs/ui-grade/android-round-40/neon.md) cleared tablet and foldable. Every reviewer must score every target strictly above 8.0 Overall in this round.

| Reviewer | Target | Overall | Platform fit | Coverage |
|---|---|---:|---:|---:|
| Astra | Phone | 8.2 | 8.5 | 53/76 |
| Astra | Tablet | 8.5 | 8.8 | 54/77 |
| Astra | Foldable | 8.4 | 8.8 | 54/77 |
| Opus | Phone | 7.6 | 7.9 | 52/71 |
| Opus | Tablet | 7.5 | 7.8 | 55/73 |
| Opus | Foldable | 7.6 | 8.0 | 55/73 |
| Neon | Phone | 7.9 | 6.9 | 51/74 |
| Neon | Tablet | 8.3 | 8.4 | 51/74 |
| Neon | Foldable | 8.4 | 8.5 | 51/74 |

Astra reviewed all 932 frames with no prior score exposure. The sole checklist failure on each target was minor (COPY-01). The Trim silence toolbar labels both describe the change to Gentle, even though Undo restores Off. The captured values and history traversal were correct. Astra also noted awkward enlarged date and duration wrapping, same-show artwork ambiguity, and a roughly 44dp exported SeekBar rectangle. Effective hit bounds remain unverified.

Opus opened about 260 frames and reported no prior PodList scores. No observed checklist failure or cap applied. The main deductions concerned Episode recognition, the two equally prominent Playlist actions, crowded Library controls, ambiguous previews and tablet space use. Opus saw five lines of check names and generated a temporary image in the evidence directory. The image was removed and all 1,899 files from the 22 original capture manifests verified again.

Neon reported no prior scores. On phone the light expanded player placed its drag handle inside the camera cutout area, capping Platform fit at 6.9 (WIN-03). A regression test reproduced the 74px clearance instead of the required 136px when the status bar was shorter than the cutout. All three targets also had a minor wording mismatch in the Add to a Playlist swipe option (COPY-01). Other observations concerned single-choice dismissal, manual sync retry latency and high-contrast color roles.

The reported phone ratio of 3.14:1 sampled antialiased pixels on the selected row’s Playback Position track. The center pixel was #666672 on #DFE1F9 (4.39:1) on all three targets. The leading selection marker already uses the primary color. The 1280dp tablet frame shows 512dp artwork and vertically centered controls. The queue requires opening Entries. The artwork-only design remains in force.

All 669 JVM tests, 11 verifier tests and 27 emulator tests passed. Lint reported zero errors and 47 warnings. All three devices recovered their drafts after a verified process kill. All four Boat VMs were stopped after capture. The 22 manifests cover 932 screenshot and tree pairs, including 177 APKsim pairs. Of 93 reference measurements, 89 agreed within 0.41dp. The light phone player differed by 6.48dp at the seek bar, Play and Sleep, and 24dp at the collapse button. For that entire flow use the emulator sequence. All six corresponding APKsim pairs are diagnostic only.

All 125 targeted checks passed. The landscape phone player now fits the date and duration in two columns. Swipe right, Swipe left and Resume with context each recorded the correct action, restored the prior value on Undo, then reapplied the new value on Redo on all three emulators. All five measured Settings labels stayed in place through their respective changes. Offscreen Trim silence still returned into view. On phone and tablet the Listening stats baseline measured 4.25:1 in light mode. Device tests and screenshots do not establish live TalkBack behavior, hardware response times or physical hinge ergonomics.

**After capture** the local APK `300b617c63db` names the destination values in Settings history, groups enlarged player metadata on a separate line, and clarifies preview titles. Play last is the filled append action. The five Library controls retain their targets beside a compact title on narrow panes. Both debug APKs built, all 671 JVM tests passed and lint reported 45 warnings with zero errors. These changes await emulator verification and a new independent review.

## Android round 39 · phone, tablet and foldable · 19 December 2026

[Round 39 brief](docs/ui-grade/android-round-39/BRIEF.md) · APK `4f9b69084efc` · 280 verified source files. [Astra](docs/ui-grade/android-round-39/astra.md), [Opus](docs/ui-grade/android-round-39/opus.md) and [Neon](docs/ui-grade/android-round-39/neon.md) all passed tablet and foldable. Only Neon passed phone. Every reviewer must score each target strictly above 8.0 Overall on this build.

| Reviewer | Target | Overall | Platform fit | Coverage |
|---|---|---:|---:|---:|
| Astra | Phone | 7.9 | 8.2 | 50/72 |
| Astra | Tablet | 8.2 | 8.6 | 50/72 |
| Astra | Foldable | 8.3 | 8.7 | 50/72 |
| Opus | Phone | 7.8 | 8.5 | 53/72 |
| Opus | Tablet | 8.1 | 8.7 | 56/74 |
| Opus | Foldable | 8.2 | 8.8 | 56/74 |
| Neon | Phone | 8.3 | 8.5 | 45/72 |
| Neon | Tablet | 8.2 | 8.4 | 47/74 |
| Neon | Foldable | 8.4 | 8.6 | 47/74 |

All three reviewers reported no prior score exposure. Astra reviewed all 910 pairs, Opus opened approximately 245 frames and Neon opened 67 app images and examined all 733 emulator trees. Astra found a major DATA-04 failure on all three targets. Selecting Star for Swipe right left Undo pointing at Mono audio. The captures ended before invoking that shortcut. Source confirmed that the swipe and Resume with context changes skipped history. Neon highlighted the same inconsistency and flagged the Listening stats baseline at 1.62:1 (APPEAR-04). Opus’s only failed checklist item was TYPE-05 on phone. In landscape the player gave the Episode action 90dp, clipping the date and duration on both sides and capping Typography at 6.9. The wider layouts retained the artwork-led design and a compact cluster of mini player controls. Live TalkBack, physical hinge ergonomics and timed performance remain unverified.

All 665 JVM tests and 11 verifier tests passed. Lint reported 47 warnings and zero errors. The original device suite had two failures per target. Both accessibility checks expected the previous Episode label without its duration. The corrected assertion checks the full localized label for the 30-minute fixture, retaining role, focusability, uniqueness and platform node checks. All nine tests then passed on each emulator. Installed app hashes were verified before the reruns. The original tests and results remain alongside the test-only correction, digest and rerun logs in the evidence.

The 910 verified screenshot and UI-tree pairs include 177 APKsim pairs. All 93 reference measurements agreed within 0.41 dp. All 61 targeted checks passed. Undo and Redo occupy identical bounds across the two measured Playlist states on tablet and Fold. Consecutive Normalize volume and Mono audio edits persisted through two Undos and two Redos on each emulator. Swipe right stayed open after choosing Star and closed with Done. The phone Listening stats chart shows both dates above the mini player. The four Boat VMs were stopped.

The app now uses frame time for drag autoscroll, a static test tag for Settings, stable feed keys for import rows and consistent device wording. Unit tests compare scroll distances at simulated 60, 90 and 120 Hz. Hardware frame pacing, live TalkBack, cross-app OPML drops and physical hinge feel remain unverified.

**After capture** the action grid uses the available pane width and text size. At 376dp it now gives each of two buttons 180dp. The regression test reproduced the failure before the change and now checks the full label at 100%, 130% and 200%. Short lists use tighter padding, the Podcast progress line follows its metadata and the Timeline tab keeps the same visible name at all sizes. The spoken name remains Listening Timeline. The local follow-up APK `03a27bbc50db` passed 666 JVM tests with zero lint errors and 47 warnings. Round 40 includes these changes and the subsequent Settings fixes.

## Android round 38 · phone, tablet and foldable · 18 December 2026

[Round 38 brief](docs/ui-grade/android-round-38/BRIEF.md) · APK `1c9820b93ed1` · 278 verified source files. [Astra](docs/ui-grade/android-round-38/astra.md) cleared all three targets. [Opus](docs/ui-grade/android-round-38/opus.md) scored all three below target. [Neon](docs/ui-grade/android-round-38/neon.md) cleared all three. Six of nine scores passed. Round 38 missed the milestone. Each reviewer must give each target an Overall score strictly above 8.0 on this build. UI_Guidelines at `0c0e8dd` adds guidance on separating emulator delay from app behaviour during fold transitions.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.3 | 8.6 | 49/72 (68.1%) |
| Astra | Tablet | 8.4 | 8.7 | 51/74 (68.9%) |
| Astra | Foldable | 8.4 | 8.8 | 51/74 (68.9%) |
| Opus | Phone | 7.9 | 8.4 | 53/72 (73.6%) |
| Opus | Tablet | 7.7 | 8.2 | 56/75 (74.7%) |
| Opus | Foldable | 7.9 | 8.5 | 56/75 (74.7%) |
| Neon | Phone | 8.6 | 8.6 | 49/71 (69.0%) |
| Neon | Tablet | 8.5 | 8.5 | 51/73 (69.9%) |
| Neon | Foldable | 8.7 | 8.7 | 51/73 (69.9%) |

Astra surveyed all 885 images, checked 93 anchors and reported no prior score exposure. No blocker or major failure was established. DRAG-05 failed at minor severity on all three targets on code evidence. Invalid OPML drops could silently fail. Volume boost used a toolbar acknowledgment while the adjacent Normalize volume and Mono audio switches used snackbars. The captures reset each switch between trials and did not test tightly spaced edits.

Opus inspected about 700 frames and disclosed no prior PodList score exposure. No major or blocker was found. FLOW-07 failed at minor severity on tablet and Fold. Between feedback/04c and 06, the history button moved from the directory to the detail header by 750 dp on tablet and about 492 dp on Fold. Opus also identified the switch feedback mismatch, ambiguous “Set” wording, spare room around tablet artwork and the recognition cost of name-free playback.

Neon opened 88 PodList images and checked all 885 pairs programmatically. No prior scores, checklist failures or caps were reported. The audit flagged the swipe picker’s immediate dismissal, copy differences and low visual separation in Listening stats. The Fold progress track measured 4.39:1 inside the solid region. The lower automated sample came from an antialiased edge. The 550 ms hover probe did not establish tooltip behavior. Frame pacing and semantics update costs were source-level risks only.

All 659 JVM tests, 11 verifier tests and nine instrumentation tests per device passed. Android lint reported 47 warnings and zero errors. The 22 manifests cover 885 verified image and tree pairs, including 177 APKsim pairs. All 93 anchor measurements agreed within 0.41 dp. The three regular Boat VMs and small APKsim VM were stopped after retrieval.

All 35 targeted checks passed. The desktop-width tablet shows artwork and Entries alongside stationary transport controls. Views and Library preview headings align, Refresh and Search are adjacent, and the empty Library points to Add podcasts. All three connected profiles reached Listening stats with listening history. All three standalone profiles displayed named audio edits and returned to an entirely offscreen Trim silence row after both Undo (Off) and Redo (Gentle). The Fold cover retained one “quiet” query and one Episode after keyboard dismissal.

Global and podcast settings now share keyed scroll destinations. OPML results and failures render as individual lazy rows. The 10,000-row test verifies indexing and deferred composition. The device reversal checks cover the global Trim silence row. Large-import performance, live TalkBack, physical hinge behaviour and hardware latency remain unmeasured.

After Astra’s review, a database test reproduced a lost edit on the protocol 12 path. Starting from the same displayed choices, enabling Mono audio after Normalize volume erased the first choice. Local APK `7ddf5e541122` now applies one effect to the latest stored choices within the write transaction. The regression verifies both global and individual podcast settings, two Undos, two Redos and a redundant write. The build also aligns Volume boost feedback and explains rejected OPML drops. All 662 JVM tests passed and lint reported 47 warnings and zero errors. These changes need separate device verification and are outside the frozen review.

After Opus’s review, local APK `50fb69835a90` keeps history in the directory when two panes are visible, uses “Changed” for completed edits, and adds duration to the Episode action. The tablet player sizes artwork to the available portrait width and increases control spacing in roomy layouts. The 720 dp portrait content test measures 480 dp of artwork. Navigation stays reachable and Entries remains optional. All 663 JVM tests passed. Lint reported 47 warnings and zero errors. The history position and player layout changes await new emulator captures.

## Android round 37 · phone, tablet and foldable · 18 December 2026

[Round 37 brief](docs/ui-grade/android-round-37/BRIEF.md) · APK `d05444cf900c` · 276 verified source files. [Astra](docs/ui-grade/android-round-37/astra.md) cleared all three targets. [Opus](docs/ui-grade/android-round-37/opus.md) scored all three below target. [Neon](docs/ui-grade/android-round-37/neon.md) cleared all three targets. Six of nine scores passed. The milestone requires all nine Overall scores to exceed 8.0 in one round.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.2 | 8.5 | 49/71 (69.0%) |
| Astra | Tablet | 8.4 | 8.7 | 51/73 (69.9%) |
| Astra | Foldable | 8.3 | 8.8 | 51/73 (69.9%) |
| Opus | Phone | 7.3 | 7.6 | 48/71 (67.6%) |
| Opus | Tablet | 7.3 | 7.8 | 51/73 (69.9%) |
| Opus | Foldable | 7.2 | 7.7 | 51/73 (69.9%) |
| Neon | Phone | 8.4 | 8.6 | 51/72 (70.8%) |
| Neon | Tablet | 8.3 | 8.4 | 53/74 (71.6%) |
| Neon | Foldable | 8.5 | 8.6 | 53/74 (71.6%) |

Neon opened 67 screenshots and audited the 857 pairs without prior score exposure. No checklist failures or caps were reported. Audio Undo lacked a scroll destination and import results were rendered in one item. The 200% Playlists label spans the rail in the UI tree, but the rendered glyphs in large/10 have at least 12 dp of horizontal clearance on both sides on tablet and Fold. The Play now icon already has a tooltip. The hover capture waited over 1.9 seconds before even starting the tree dump, so it cannot establish whether a transient tooltip appeared.

Astra reviewed all 857 pairs and reported no prior score exposure. The sole checklist failure was minor (COPY-01). All four audio edits used the same generic history label on all three devices. Both tabletop Library captures show only 22 px of the bulk Download Rule hint. Other concerns include distinguishing same-show Episodes when artwork is missing and the distance between transient and persistent history actions on tablet.

Opus opened about 350 images and used trees and logs for the rest. No prior scores were seen. There were no major failures or blockers. Both tablet and Fold failed FLOW-05 and FLOW-06 at minor severity. On both displays the Views fallback heading sits about 14 dp below its peer and the empty Library suggests typing into a field that is absent. The reserved history slot also leaves a 48 dp gap between Refresh and Search. Undoing Playlist creation moves the Playlist to Trash. We kept that recoverable path and clarified the action labels. The artwork-led player still has a recognition cost when Episodes share art.

The evidence contains 857 verified screenshot and UI-tree pairs, including 177 APKsim captures. All 93 reference anchors agreed within 0.41 dp. All 650 JVM tests, 11 capture verifier tests and nine instrumentation tests per emulator passed. Lint reported 47 warnings and no errors. All three profiles recovered the draft after a confirmed process kill.

On the Fold cover, typing “quiet” into the reopened Search kept a single “quiet” and one Episode through keyboard dismissal. The 200% phone navigation items now measure 96 dp high. The tablet’s enlarged Playlists and Default titles both fit with their actions. The Playlist preview uses “Now in” and an empty first View yields a Latest Episodes section without an unrelated heading.

Audio availability now loads with the screen. Each unavailable effect explains the server requirement. All three standalone profiles recorded off and on states for Volume boost, Normalize volume and Mono audio. Settings returned partway down the list, so separate standalone captures verified the Trim silence sheet, including a fresh phone VM. On each target the heading and description share a left edge and choosing Gentle updates the value. The replay fixture cannot establish real audio quality. Live TalkBack, physical hinge feel and hardware performance remain open.

After Astra’s review, local APK `43ffcbe4f4ed` added specific playback history descriptions and named the outcome of reversing Playlist creation. The upper tabletop Library now uses a single-line selection action with its explanation on the accessibility action and the selection page. All 655 JVM tests passed, including native text rendering at enlarged sizes. Lint reported 47 warnings and no errors. These changes are outside the frozen round 37 evidence and still need emulator verification.

After Opus’s review, local APK `6d639396948b` aligned the Views and Library headers, pointed empty Library search guidance to Add podcasts, and placed Refresh beside Search. Opening Entries on flat tablets at least 1200 dp wide with text below 150% now shows the queue, artwork and transport together. The artwork remains visible and the transport stays fixed. All 657 JVM tests passed, including header geometry, playback controls and narrower or enlarged layouts. Lint reported 47 warnings and no errors. This build still needs emulator capture and independent review.

## Android round 36 · phone, tablet and foldable · 18 December 2026

The current Android milestone requires Astra, Opus and Neon to each award Overall **above 8.0** on all three profiles in the same round. Opus takes over from Fable for this round. Earlier reports remain historical.

[Astra](docs/ui-grade/android-round-36/astra.md) cleared all three targets. [Opus](docs/ui-grade/android-round-36/opus.md) scored all three below the threshold. [Neon](docs/ui-grade/android-round-36/neon.md) cleared all three. Six of nine scores exceeded 8.0, so round 36 did not clear the milestone.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.4 | 8.6 | 53/70 (75.7%) |
| Astra | Tablet | 8.5 | 8.7 | 55/72 (76.4%) |
| Astra | Foldable | 8.6 | 8.9 | 55/72 (76.4%) |
| Opus | Phone | 7.9 | 8.3 | 49/71 (69.0%) |
| Opus | Tablet | 7.7 | 8.2 | 50/73 (68.5%) |
| Opus | Foldable | 7.8 | 8.4 | 50/73 (68.5%) |
| Neon | Phone | 8.4 | 8.7 | 47/70 (67.1%) |
| Neon | Tablet | 8.5 | 8.6 | 49/72 (68.1%) |
| Neon | Foldable | 8.5 | 8.7 | 49/72 (68.1%) |

Astra inspected all 832 screenshots and reported no prior score exposure. The only failed check was APPEAR-10, minor, on all three targets. The connected and standalone Settings trees confirm that Trim silence changes availability while its text styling stays the same. Astra also saw 25 tablet and 13 Fold occurrences of partially visible rows whose labels had scrolled out of the accessibility tree. Live TalkBack traversal is still needed to tell whether those fragments receive focus. Same-show artwork, the position of history actions on large screens and repeated Playlist summaries on the enlarged Fold remain design opportunities.

Opus viewed about 316 frames, reported no prior score exposure and found no checklist failures. Opus also flagged audio settings availability. The Fold cover probe confirms that typing “quiet” into a reopened Search appended to the previous query and returned no results. Other findings concern the two Playlist presentations, an empty View heading above unrelated suggestions, inconsistent binary controls and Library copy. Opus suggested centering the tablet column. In the emulator trees for light steps 00, 30 and 41 the detail pane spans x=1032–2560 px and its content x=1204–2388 px, leaving equal 86 dp margins. Use of that space remains a design question.

Neon opened 63 PodList images and audited 655 emulator trees, with no prior score exposure. COPY-01 was the sole minor failure. The protocol number in Settings and unclear availability were addressed after capture. Other findings include the extra indent in the Trim silence sheet, tight bottom navigation at 200%, stacked toolbar actions even when titles fit and a late server notice that could move rows. In the tablet image the Playlists label has about 12 dp of space on each side. Its accessibility bounds include that padding. Physical performance, live assistive technology and hinge ergonomics remain unverified.

The [round 36 candidate](docs/ui-grade/android-round-36/BRIEF.md) comes from the working tree based on `86a7c561`, APK `41d1d0914568`. It centers detail columns, anchors Add and Sleep to their panes, gives tabletop lists room above the fold, keeps shared toolbar actions in place and gives the mini player a filled transport control. Artwork tooltips identify the Episode on demand. Informational labels use secondary text.

All 645 Android JVM tests and 11 capture verifier tests passed. The three Android 16 emulators each passed nine instrumentation tests. Lint reported 47 warnings and no errors. The Android 17 APKsim runs verified 177 image and Compose tree pairs. On all three simulated layouts, Search and Settings retained identical bounds wherever present across the three roots. Sampling the 15 min button on the Sleep sheet gave 4.07∶1 border contrast in light and 5.39∶1 in dark.

The evidence contains 832 verified pairs, including standalone audio settings and Listening stats on all three profiles. All 93 reference measurements agreed within 0.41 dp. Each device recovered the draft after a confirmed process kill. Direct emulator pixel samples matched the simulated Sleep border ratios, and the shared toolbar actions held their positions.

The [playback and scrolling experiment](docs/performance/android-playback-reads.md) used separate diagnostic builds. The snapshot reuse change in the later local APK `2336c924ac30` passed 646 JVM tests. It is outside this audit.

After Astra’s review, local APK `d26cd6bc842c` added “Server update required” to each unavailable audio effect. A 320 dp test at 200% text verifies the reason remains visible without the section heading and that the setting becomes usable when supported. All 647 JVM tests passed. Lint reported 47 warnings and no errors. This build has not been recaptured or graded.

The subsequent local APK `9d9a195e12a8` selects the previous query on explicit Search requests. It also distinguishes the Playlist preview, simplifies the empty View fallback and Library guidance, and uses switches for supported global Mono audio and Normalize volume. Podcast overrides still offer Default. All 648 JVM tests passed, including repeated Search entry and editing in the middle of a query. Lint reported 47 warnings and no errors. Device verification and grading are pending for these changes.

## Android round 35 · phone, tablet and foldable · 16 December 2026

**Round complete on 18 December. Six of nine Overall scores exceeded 8.0.** [Astra](docs/ui-grade/android-round-35/astra.md) and [Neon](docs/ui-grade/android-round-35/neon.md) cleared the threshold on all three targets. [Fable](docs/ui-grade/android-round-35/fable.md) scored each below it. The milestone (`pod-apx.35`) stays open until all nine scores exceed 8.0 in one round.

All three reviewed the [same frozen APK](docs/ui-grade/android-round-35/BRIEF.md) (`017ff40aa135`) captured on 16 December. On 18 December the APK hash and frozen source checksums matched, and all 799 indexed image and tree pairs were present. The working checkout differed in 32 files listed in the Android source manifest. Subsequent rotation, keyboard and fold handoff checks cover specific scenarios and do not replace these full-app grades.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.2 | 8.5 | 50/73 (68.5%) |
| Astra | Tablet | 8.4 | 8.7 | 52/75 (69.3%) |
| Astra | Foldable | 8.3 | 8.8 | 52/75 (69.3%) |
| Fable | Phone | 7.6 | 8.3 | 63/75 (84.0%) |
| Fable | Tablet | 7.5 | 8.2 | 65/76 (85.5%) |
| Fable | Foldable | 7.6 | 8.3 | 65/76 (85.5%) |
| Neon | Phone | 8.3 | 8.6 | 63/75 (84.0%) |
| Neon | Tablet | 8.1 | 8.4 | 64/76 (84.2%) |
| Neon | Foldable | 8.4 | 8.7 | 64/76 (84.2%) |

All three reported no prior score exposure and found no blockers or major failures in the full audit. Astra inspected all 799 indexed screens and three diagnostics. Fable examined about 320 frames on contact sheets plus 12 at reading scale. Neon opened 81 PodList screenshots. Fable and Neon each audited all 622 indexed emulator trees programmatically. Coverage uses each reviewer’s applicable checks from the full 81-ID checklist, counting both passes and failures as observed.

**Reconciled findings**

- Fable found no failed checklist items and applied no score caps. Spacing and density scored 7.2 on phone, 6.9 on tablet and 7.0 on Fold. Phone clarity also scored 7.2. Fable and Neon both flagged unused tablet width. In `tablet/light/32-f2-03-episode.xml`, the 592 dp detail column leaves 30 dp beside the directory and 142 dp at the outer edge. Fable also flagged window-centred Add and Sleep sheets covering part of the directory. In Fold tabletop, the upper directory cuts into the third podcast while three Episode rows fit below the hinge (`pod-apx.4.59`).
- The light emulator trees confirm that Settings moves 48 dp left on Library compared with Views and Playlists on all three targets. Search makes the same move between Views and Library. The extra Library overflow action accounts for the difference. Fable also noted the mini player's low-emphasis Play fill, although its glyph is legible. Preserve the owner's artwork-led player when improving identification (`pod-apx.4.94`).
- Fable measured the same Sleep borders as Neon but treated them as polish because the labels identify the presets. The two reviewers differ on severity. Fable's concern about database updates during scrolling remains unmeasured (`pod-apx.4.95`). The current route reads on revision changes. The player reads Episode detail or Entries only when their respective pages are active, including side-by-side Entries. The code does not establish three simultaneous reads on every write.
- Neon flagged two minor failures on all three targets (`pod-apx.4.93`). Resampling the 15 min Sleep preset in each target’s `player/03-f4-03-sleep` and `dark/03-f4-03-sleep` confirmed border contrast of 1.55:1 in light and 1.84:1 in dark (APPEAR-04). The pixels and trees in `light/32-f2-03-episode` and `player/05a-switch-choices` confirm that the noninteractive “Active Playlist” status and “Switch and play” heading use the same blue as actions (APPEAR-10).
- Astra flagged the mini player’s Playlist tooltip (PTR-04, minor). Neon passed the check based on other tooltips. All six mini-player trees name the Playlist and count without saying that the button opens the Playlist. A later build corrected the wording and icon under `pod-apx.4.81`.
- Tablet spacing was Neon’s lowest category (7.7). Neon noted unused space beside the 640 dp content column and a crowded rail. At 200% text, the “Playlists” accessibility bounds span the 110 dp rail on tablet and Fold. Checking the actual glyph pixels in `large/10-f1-01-playlists` shows about 8 dp left and 6.5 dp right clearance on both. The zero margin applies to the control bounds. The text is visible.

Other observations concern distinguishing Episodes with identical covers, locating Undo and Redo across panes, and associating actions with partially scrolled titles in tabletop mode. The Redo command still names Outdoors and works after moving to Settings. Its position changes between panes on tablet and Fold.

**Verification**

- Ctrl+F now retains an explicit focus request while Now Playing collapses. On all three emulators, Search accepted R without a tap and Delete cleared it. Entries and the switch to Commute kept the keyboard closed, including a second visit to Entries on Fold.
- On phone at 200% text the first guide step offers Add podcasts, which also works after Hide. The Playlist switcher explains when switching starts playback. Redo names the Playlist being created. The shorter tabletop header leaves room for three Episode rows in the captured Fold posture.
- Play next kept Entry two current and inserted the chosen Episode third. Switching to Commute started its first Entry. On every target the Outdoors draft survived a verified process kill, and 11 controls stayed in place through a sync failure and successful retry.
- The first Fold setup lost characters and duplicated one in a scripted URL despite a two-second pause on either side. Grouped input worked on retry. The original build then accepted ten rapid key sequences and ten pastes each on the phone and Fold after capture. Three diagnostic frames remain separate from the grade inventory. Neon identified a possible input-state risk in the frozen source. A clean phone setup also passed, and `pod-apx.4.79` closed without reproducing the failure. The original cause remains uncertain.
- All 607 JVM tests, six verifier tests and six instrumentation tests per target passed. Lint reported 42 warnings and zero errors. Verified 799 image and tree pairs (177 APKsim, 549 primary emulator and 73 supplemental). All 93 reference comparisons matched within 0.41 dp. Live TalkBack, physical hinge handling, release performance and production playback remain unverified.

### Rotation supplement · 16 December 2026

A fresh [Astra review](docs/ui-grade/android-round-35/astra-rotation.md) covered all 20 recordings and 60 screenshot and UI tree pairs in the [rotation gallery](https://generatedpages.burmese-mountain.ts.net/podlist-android-rotation/). The same APK ran in light mode at default text size. These scores cover five scenarios through portrait → landscape → portrait. They leave the full-app grades above unchanged.

| Target | Overall for these scenarios | Portrait including return | Landscape | Stability during rotation |
| --- | ---: | ---: | ---: | ---: |
| Phone | 6.6 | 7.1 | 6.1 | 5.8 |
| Tablet | 7.6 | 7.7 | 8.2 | 7.2 |
| Foldable combined | 7.2 | 7.9 | 7.4 | 6.5 |
| Fold inner | 7.5 | 8.1 | 7.9 | 7.0 |
| Fold cover | 7.0 | 7.7 | 7.0 | 6.5 |

All 12 editing runs restored the draft, focus and keyboard at each checkpoint. Playback time advanced on the same Episode on every display. The phone clipped the New View Name label in landscape and after returning upright (WIN-03). The form scrolled unexpectedly on the phone and Fold cover (FLOW-02). Both major findings are tracked in `pod-apx.4.43`. The compact editors also put Create in different places (FLOW-07, minor). On every display Library briefly showed zero Episodes while loading five (APPEAR-11, minor, `pod-apx.4.82`). The recordings cannot establish physical-device performance, uninterrupted audio or continuity while opening and closing the Fold.

#### Rotation fixes and verification · 16 December 2026

The follow-up used debug APK `6577c3e791c44ff93c82709d2015ee073e6732f69a94574e8644ffbf2cec29b4` on the same four displays. The original gallery and independent grades above still describe the earlier build. The local archive is `podlist-grading/android-rotation-fix/result/PodList-Android-rotation.zip`.

The [rotation verifier](scripts/android-ui/verify_rotation.py) reproduced the original clipped label and form movement. The new recordings passed all 20 runs and 60 checkpoints. The verifier decoded 1,910 frames for visual inspection. All 12 editor runs kept the named draft, focus and keyboard at the checkpoints. The phone's Name label stayed 48 px high, and the first condition returned to its original pixel position in all eight View runs. Create and Discard sit beside the field in compact landscape. The Library recordings showed five Episodes without the temporary zero. Playback advanced on the same Entry on each display.

In separate tests on the phone and Fold cover, inserting a letter after rotating both ways changed “Travel” to “TraQvel” at the expected caret position. Tabletop showed the full Name label and both actions above the split keyboard. The scripted tests used light appearance, default font size and silent fixture audio.

The keyboard briefly disappears and returns in some compact rotations. On the Fold it also reopened after an injected Back press. In a local-only cover test, repeated swipes settled with the keyboard still visible and only 22 of the Name label's 44 px in view. The label was already clipped before the next turn and returned to the same position afterwards. This separate dismissal and scrolling case was recorded as `pod-apx.4.83`. The supplemental screenshots, UI trees and logs are in `PodList-Android-editing-probes.zip` beside the rotation archive.

#### Live rotation and keyboard regrade · 16 December 2026

A fresh [Astra review](docs/ui-grade/android-round-35/astra-live-input.md) covered all 24 recordings of debug APK `0cfc6b28d772e2a858c2e818f1582923aaac02f07d9fb49b1d71257ec88d5434`. The reviewer used UI_Guidelines `05ce726` and reported no prior score exposure. These scores cover the recorded tasks only. The full-app grades above stand.

| Display | Overall | Portrait and return | Landscape | Rotation stability | Keyboard stability |
| --- | ---: | ---: | ---: | ---: | ---: |
| Phone | 8.4 | 8.6 | 8.0 | 8.6 | 8.3 |
| Tablet | 8.3 | 8.0 | 8.7 | 8.0 | 8.7 |
| Foldable combined | 7.7 | 8.6 | 8.2 | 8.0 | 6.5 |
| Fold inner | 7.8 | 8.8 | 8.7 | 7.8 | 6.6 |
| Fold cover | 7.6 | 8.5 | 7.9 | 8.5 | 6.5 |

All 20 rotation runs and four keyboard runs passed the automated checks. The verifier decoded 2,508 frames and checked 80 stills with their UI trees and state. Both Back presses dismissed the keyboard on every display. The last condition was reachable, the full Name label returned on scrolling up and tapping the field resumed editing. A regression test reproduced three editor mounts during one keyboard cycle before the fix. Keeping the visibility check inside the app bar reduced that to one. The local archive is `podlist-grading/android-rotation-fix/keyboard/PodList-Android-rotation.zip`.

Astra applied FLOW-01 to the delay between the caret appearing and Create View moving above the Fold keyboard. The button stayed at its original position for at least 989 ms on the inner display and 698 ms on the cover, then moved 288 dp and 312 dp respectively. These observations come from single emulator recordings. They cannot distinguish app work from system keyboard or VM latency. Physical-device timing remains open in `pod-apx.4.84`.

#### Fold posture correction and focused keyboard review · 16 December 2026

Changing from book to tabletop rebuilt the editor and repeated its initial focus request. Waking the cover could also focus the first text field without a tap. New View and New Playlist now remember the initial request for the current visit, above the pane layouts. Rebuilt fields wait for a tap in touch mode while remaining available to hardware keyboards and accessibility services.

Debug APK `b90ca7dce25394b9d0dcebc6958743264cecbcdfc9975acc284e1b316d0f3efc` ran on all four displays. The [focused Astra review](docs/ui-grade/android-round-35/astra-draft-keyboard.md) covers New View keyboard interaction. The local archive `podlist-grading/android-rotation-fix/keyboard/checked-input/PodList-Android-keyboard.zip` contains six clips, 884 decoded frames on timestamped sheets, 40 checkpoints, frozen app source and test logs.

| Target | New View keyboard interaction |
| --- | ---: |
| Phone | 8.3 |
| Tablet | 8.4 |
| Foldable combined | 8.2 |
| Fold inner | 8.4 |
| Fold cover | 8.0 |

Astra found no major failure or blocker in this task. The review treated the footer moving with the requested keyboard as a deliberate resize. The earlier rotation review applied the 500 ms rule to the delay before that movement. The timing question remains open. The cover can show a cursor handle on a partly visible field after scrolling, and the phone can briefly show the rail with a partially clipped Name label and match count during rotation (`pod-apx.4.86`). These narrower grades do not replace the rotation or full-app scores.

The draft and process survived all 14 Fold checkpoints. Back kept the keyboard closed through book, tabletop, cover and return to flat. Tapping Name resumed input. The active keyboard survived both cover rotations at the checkpoints. A separate cover test typed “Travel”, dismissed the keyboard, tapped Name and appended “ogue” to produce “Travelogue”. Phone and tablet retained the field and keyboard through both rotations. These tests used API 36 emulators in light mode at default type size. Live TalkBack, physical hinges and hardware latency remain unverified.

The six device checks passed on each display. The first cover run exposed an unnamed Episode row in the test fixture at the top of the window. Adding system insets to the fixture kept it clear of the status bar. All six cover checks passed with the same app APK and unchanged assertions (`pod-apx.4.85`).

#### New View rotation and resumed typing · 16 December 2026

[Astra’s independent review](docs/ui-grade/android-round-35/astra-draft-polish.md) found no unintended keyboard reopening, loss of the input target or uncommanded layout movement.

| New View interaction | Phone | Tablet | Fold combined | Fold inner | Fold cover |
| --- | ---: | ---: | ---: | ---: | ---: |
| Astra Overall | 8.9 | 8.9 | 8.7 | 8.7 | 8.6 |

Debug APK `e42c03a79fb8f906f058000b767b808eed9f9af41ed12d8ab8ddfafa3eca9df6` ran on the same four API 36 emulator displays. The local archive `podlist-grading/android-35-polish/PodList-Android-keyboard.zip` includes the source, scripts, Android keyboard logs, eight recordings and timestamped sheets of all 1,224 encoded frames. Run the [rotation verifier](scripts/android-ui/verify_rotation.py) with `--draft-only` for this archive.

New View now uses the full compact landscape width as soon as Android reports the keyboard visible. The phone entered landscape without an intermediate rail beside the field. On the Fold cover a drag with the keyboard closed left 68 of 159 px of Name visible. The field released focus without scrolling back. All four displays accepted an insertion after tapping Name again and restored “Travel” after deleting the inserted letter. The separate Fold posture sequence kept the same process and draft through all 14 checkpoints.

On the Fold inner display and cover, Android logged the first keyboard request 100 ms and 105 ms after the pre-tap marker. The matching keyboard-shown callbacks followed those requests by 1,163 ms and 782 ms respectively. These single runs include injected input and emulator overhead. They do not measure touch latency on a physical Fold. That check remains open under `pod-apx.4.84`.

In a separate Fold test, each display put Q in the intended position twice when End and three Left keys were sent individually, 250 ms apart. Sending all four keys together in one Android shell command produced inconsistent positions on both displays. Check physical keyboard repeat and compare with a plain Compose field (`pod-apx.4.87`). The phone hierarchy also exposes a partially visible Played row without its labels at the keyboard edge. Live TalkBack traversal remains unverified (`pod-apx.4.88`).

Typing directly into a new draft appended “Travel” to “New View”. Astra recommends selecting the generated default on first entry while preserving subsequent cursor choices (`pod-apx.4.89`).

All 615 Android unit tests, the 11 capture-verifier tests and six instrumentation checks on each of the four displays passed. Debug lint reported 42 warnings and no errors. These results cover the default light theme and English locale on emulators. The focused grade leaves the earlier full-app grades unchanged.

#### New View input fixes · 16 December 2026

Build `f306a97744e3c34336b29d42dd8e9e4d20ae95f221dbaddd4ca758e39004d51b` is an engineering recheck after the [focused Astra grade](docs/ui-grade/android-round-35/astra-draft-polish.md). The scores above belong to the earlier build. This recheck has no independent grade.

The old field lost arrow movements even in a local test dispatching End and three Left keys without a redraw. The state-based Compose field retained them. New View now starts with the generated name selected, uses the live text buffer for selection and retains the existing draft storage. Across phone, tablet, Fold inner and cover, typing directly produced “Travel” on first entry. All 12 batched and four paced insertion checks produced “TraQvel”. The phone restored “Travel” under a new process ID. After Tab returned focus to Name, Q went back into the same position.

The phone accessibility tree now names the 11 dp strip of Played at y=1256–1285 px while the keyboard is open. The platform test verifies a visible, clickable, focusable row with its own “Played” label and “Any” value and activates it through the Android accessibility API.

On the phone with TalkBack 16 running, Tab moved focus from Name through Published, Podcasts, Mentions and Played to Starred. Shift+Tab returned through Played to Mentions. Leaving Name dismissed the keyboard and it stayed closed. Injected gestures and shortcut keys did not demonstrate TalkBack traversal across the clipped row with the keyboard open. The VM had no audio output. Spoken feedback, physical keyboard repeat and physical Fold timing remain unverified.

The local archive `podlist-grading/android-35-input-fixes/PodList-Android-input-fixes.zip` includes eight recordings, 1,150 decoded frames on timestamped sheets, the restart and TalkBack probes, and all 14 Fold posture checkpoints. Use `verify_rotation.py --draft-only` for the four rotations and editing sequences. The verifier now fails an incorrect insertion position, including both earlier Fold examples. All 619 Android unit tests, 11 verifier tests and seven instrumentation checks per display passed. Debug lint reported 42 warnings and no errors.

### Live folding and unfolding · 16 December 2026

[Astra’s focused review](docs/ui-grade/android-round-35/astra-handoff.md) scored **7.1 for closing, 6.4 for opening and 6.5 overall**. The repeated reading-position loss was a major FLOW-02 failure. It caps Consistency and polish at 6.9 for opening and the combined task. The intermediate layouts were a minor APPEAR-11 failure. These task scores leave the full-app grades above unchanged.

The Pixel 9 Pro Fold emulator completed 17 round trips on the same debug APK as the keyboard follow-up (`f306a977`). Fifteen began on the inner display and two on the cover. Each included one close and one open. The app kept the same process through each trip. Playback advanced in both player runs. New View retained the draft, focus and the requested keyboard state, including after deliberately dismissing the keyboard.

The initial review led to two Beads issues.

- **Closing · pod-apx.4.91.** The cover briefly displays both panes at compact width. In `direct/cover-scroll/display.webm` around 15.8–16.2 s, the Views heading shrinks to a letter and the Episode title breaks into fragments before the single pane appears. The Android recording also shows the compressed layout.
- **Opening · pod-apx.4.90.** In `runs/scroll` and both `position/runs/workshop-*` repeats, “The workshop as a notebook” starts 147 px below the results viewport, stays there on the cover and returns 36 px below it. The 111 px shift (45.5 dp) hides the preceding progress fragment. Three repeats at a different mid-list position and both cover-start trips returned exactly. A separate bottom-of-list case reached the limit of the taller viewport.

On opening, Search also moved sideways as the directory appeared. In one New View recording the keyboard briefly covered the footer. The Name field remained visible. The recording cannot separate the app’s layout timing from Android’s keyboard timing.

Android showed its swipe screen on every close. The capture script dismissed it without relaunching PodList. Frames behind it are unobserved. The silent fixture and software-rendered emulator leave physical timing, hinge behavior and uninterrupted audio unverified.

The local archive `podlist-grading/android-35-handoff/PodList-Android-fold-handoff.zip` contains two recordings per trip, 51 native screenshot and UI tree pairs, 5,794 timestamped frames across the two recorders, logs, capture helpers, frozen source and checksums. The two recorders capture the same events with different framing and timing.

#### First live Fold recheck · 16 December 2026

[Astra’s independent recheck](docs/ui-grade/android-round-35/astra-handoff-fix.md) scored **8.5 closing, 7.3 opening and 7.8 combined** on debug APK `5674d2df`. The navigator now starts at the destination display’s pane count. The app keeps the route stack and pane content across the change. A regression test caught the previous intermediate widths of 221 dp on the cover and 772 dp on the inner display. The measured detail widths now go from 420 to 443 and back to 420 dp.

All three Workshop trips kept the title 147 px below the results viewport. The Voyager title stayed 311 px below it in both directions. Near the end, the taller cover shifted the list by 54 px to fill its viewport. Reopening retained that shift, leaving only 5 px of the last Episode’s metadata visible.

The editor kept its draft but moved sideways another 80 dp as the navigation rail appeared. One injected Back press after reopening returned to Views while the keyboard was still visible. The trip named `dismissed` therefore shows Views. A separate `keyboard-hidden` trip verifies editing with the keyboard dismissed. The local archive `podlist-grading/android-35-handoff-fix/PodList-Android-fold-recheck.zip` contains 12 round trips and two single-press recordings.

#### Live Fold editor and Back recheck · 16 December 2026

[Astra’s review](docs/ui-grade/android-round-35/astra-handoff-final.md) scored **8.7 closing, 8.1 opening and 8.3 combined** on debug APK `629a1c8f`. Each Overall score cleared 8.0. This is a focused review by Astra. The full Android milestone still requires independent reviews by all three graders on the same build.

The editor reserves rail space on its first expanded frame. When Android delivers Back to the app with the keyboard visible, the keyboard handler takes precedence over leaving the pane. Both single-press trials kept “Travel” focused and dismissed the keyboard. The next Back returned to Views. In one opening, the Create View button moved up, down and back up as Android reset the keyboard. The field remained still.

Both near-end tests exposed the limit of using window dimensions to restore a list. On reopening, the title offsets were 21 and 54 px below their starting positions. The latter briefly showed the right position before shifting again. The 12 round trips and three single-press recordings are in `podlist-grading/android-35-handoff-final/PodList-Android-fold-final.zip`. The archive preserves the failed position checks.

#### Live Fold reading-position recheck · 16 December 2026

[Astra’s review](docs/ui-grade/android-round-35/astra-handoff-position.md) scored **8.4 closing, 8.0 opening and 8.2 combined** on debug APK `261d68f5`. The opening score fell short of the strict threshold. Watching the list viewport restored both near-end positions exactly, including when Android updated its insets after resizing the window. The correction happened after a frame had already shown the cover offset. Astra measured the resulting movement in both recording streams.

The local archive `podlist-grading/android-35-handoff-position/PodList-Android-fold-position.zip` includes ten round trips, three Back recordings, logs and 315 verified checksums. All 625 Android unit tests and seven Fold instrumentation checks passed. Debug lint reported 42 warnings and no errors.

#### Live Fold viewport recheck · 16 December 2026

[Astra’s review](docs/ui-grade/android-round-35/astra-handoff-viewport.md) scored **8.6 closing, 8.2 opening and 8.4 combined** on debug APK `046c7015`. All three scores cleared 8.0. The first-measure restoration and fallback brought the same ten tasks back to their original positions. The near-end rows still shifted relative to the heading in both recordings before settling. The cover and inner displays retained the draft, keyboard intent and playback position. Two first presses of Back hid the keyboard without exiting the editor. A further press left the editor.

The local archive `podlist-grading/android-35-handoff-viewport/PodList-Android-fold-viewport.zip` contains 317 verified checksums. It records an editor setup interruption before typing and the continuation in the same app process. All 625 Android unit tests and seven Fold instrumentation checks passed. Debug lint reported 42 warnings and no errors.

#### Live Fold final reading and editor review · 16 December 2026

[Astra’s independent review](docs/ui-grade/android-round-35/astra-handoff-space.md) scored **8.6 closing, 8.4 opening and 8.5 combined** on debug APK `b262f9d7`. All three scores exceeded 8.0. This grade covers live display changes on the Pixel 9 Pro Fold emulator. The separate full Android goal still requires every grader to exceed 8.0 on every target.

Small increases in list height now leave up to 64 dp below the last Episode. In five Search trips the title stayed 44, 77, 147 or 311 px below the viewport top at every stop, including both directions at 311 px. Both recordings showed the heading and results moving together as the window settled. The independent second movement seen near the end of the list is resolved (`pod-apx.4.92`). Larger height changes, intentional scrolling and the first returning measurement are covered by the adaptive layout test.

The same podcast, playback progress, View draft, focus and keyboard intent survived. Two Back trials dismissed the keyboard and kept the draft. Another press left the editor. The Create View action rose roughly 300 dp as the split keyboard returned. Verify when it becomes tappable on a physical Fold (`pod-apx.4.84`). A briefly cropped Library frame appeared in both streams. Its origin, hidden lock-screen intervals, physical timing and audio continuity remain unverified.

The local archive `podlist-grading/android-35-handoff-space/PodList-Android-fold-space.zip` contains ten round trips, three Back checks, both recording streams for each trip, the source snapshot and 316 verified checksums. All 625 Android unit tests and seven Fold instrumentation checks passed. Debug lint reported 42 warnings and no errors.

**Capture retention.** Android round 35 and its supplements remain available locally. The earlier Android round 20–34 screenshots, matching UI trees and capture archives were retired on 16 December. The historical reports and reusable fixture inputs remain. Paths in older reports describe the evidence at review time.

## Android round 34 · phone, tablet and foldable · 16 December 2026

**Threshold missed.** [Astra](docs/ui-grade/android-round-34/astra.md) inspected all 794 indexed frames and three diagnostics for the [round 34 APK](docs/ui-grade/android-round-34/BRIEF.md), reporting no prior score exposure. Fable and Neon were quota-limited. The phone scored exactly 8.0, below the requirement for all nine scores to exceed 8.0 on one build.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.0 | 8.5 | 49/75 (65.3%) |
| Astra | Tablet | 8.2 | 8.4 | 50/77 (64.9%) |
| Astra | Foldable | 8.2 | 8.6 | 50/77 (64.9%) |

KEY-04 capped Interaction & feedback at 6.9 on all three. Ctrl+F opened Library search from the expanded player, but the field had no focus at either sample. The initial focus attempt happened while the field was still covered. This failure is separate from keeping the keyboard closed on a passive return to Entries.

- Editors using initial focus relinquish it while Now Playing covers them. A regression test reproduced focus retention before the change and now verifies that the query survives. On Fold the keyboard stayed closed during Play next, switching to Commute and reopening Entries, both on the original emulator and on a fresh VM.
- Play next kept the current Entry at position two and inserted the selected Episode third on all three devices. Each switched to the first Entry in Commute, restored the Outdoors draft after a confirmed process kill and kept 11 controls stationary through a scripted HTTP 503 and successful retry. With the phone guide hidden, Add podcasts stayed available at 200% text after returning from the form.
- The first phone setup received a truncated server address. The rejected input and diagnostic screenshot are preserved separately. Repeating with extra time for URL input succeeded. The cause is unresolved.
- 605 JVM tests, six capture checks and six instrumentation tests per target passed. Lint reported 42 warnings and zero errors. All 794 pairs were verified, including 177 APKsim pairs, 547 primary emulator pairs and 70 supplemental pairs. All 93 comparisons agreed within 0.41 dp. Live TalkBack, hinge ergonomics, production playback and physical performance remain unverified.

## Android round 33 · phone, tablet and foldable · 16 December 2026

**Preflight only.** We withheld the [round 33 build](docs/ui-grade/android-round-33/BRIEF.md) from grading after reproducing an unexpected keyboard over the Fold player. On a populated Library, Ctrl+F focused Search. After dismissing the keyboard and opening Now Playing, opening Entries brought the keyboard back. It remained after switching Playlists and returned on a second attempt. The direct evidence is in `fallback/fold` and `focus-return/fold` under the local capture root. No scores were assigned.

- After Hide on phone, Add podcasts stayed visible at normal and 200% type. Back dismissed the keyboard, then returned to the same empty Views screen with Add podcasts available.
- On each target Play next changed the queue from four to five Entries, kept the current Entry second and inserted the selected Episode third. Switching to Commute resumed its first Entry. Drafts survived process death and 11 controls stayed in place during the injected sync interruption.
- The single APK passed 604 JVM tests, six capture checks and six instrumentation tests per target. Lint had 42 warnings and no errors. All 794 screenshot and tree pairs were indexed and all 93 layout comparisons agreed within 0.41 dp.

## Android round 32 · phone, tablet and foldable · 16 December 2026

**Threshold missed.** [Astra](docs/ui-grade/android-round-32/astra.md) reviewed all 769 captures in the [frozen set](docs/ui-grade/android-round-32/BRIEF.md) and reported no prior score exposure. Phone landed exactly at 8.0. All nine Overall scores must exceed 8.0 on the same build. [Fable’s partial review](docs/ui-grade/android-round-32/fable.md) resumed on 18 December after the images and trees had been retired. It covers source and logs only, with every Overall marked unobserved. Neon remained quota-limited. Neither provided a score for this build.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.0 | 8.4 | 52/72 (72.2%) |
| Astra | Tablet | 8.4 | 8.6 | 54/74 (73.0%) |
| Astra | Foldable | 8.3 | 8.7 | 54/74 (73.0%) |

Astra found one minor COPY-03 failure. Hiding Getting started left the empty phone Views screen without guidance for adding a first podcast. The review also called out indistinct missing covers, duplicate Download actions, tabletop reading space and the lack of a completed queue insertion and switch. No major or blocker was confirmed.

- The window shows one sync notice with Try again. Server settings retain the reason and retry action after dismissal. An injected HTTP 503 followed by a successful retry left 11 measured queue and transport controls at identical pixel bounds on each emulator. The first tablet probe issued no request during the interruption. Its repeat with a longer pause on Home captured both the 503 and the 200. Both sequences are indexed. The original cause of the round 31 connection interruption remains unknown.
- The mini player places the queue fraction beside the cover. At 200% text the rendered digits and slash grew from 28 to 52 px on phone, 21 to 40 px on tablet and 26 to 49 px on Fold. The mini and expanded players expose the position with the accessible Episode identity. Both themes show one Resume action for the partly played Episode in the active Playlist. Compact directories offer up to three Episode shortcuts. Onboarding step circles grow with their numerals.
- All 602 JVM and six verifier tests passed. Lint reported 43 warnings and no errors. All 18 emulator checks passed, including the tablet rerun after a System UI dialog interrupted two tests. Every F9 draft survived confirmed process death. F6 retained a live process.
- The 769 screenshot and tree pairs include 177 APKsim, 543 core emulator, nine toolbar and 40 supplemental captures. Of 93 comparison anchors, 92 matched within 0.41 dp. The tablet setup Play button differed by 4.5 dp, so setup on that target uses emulator evidence. The light Playlist flow matched on all three. Production network behaviour, real audio, live TalkBack, physical hinges and timed performance remain unverified.

## Android round 31 · phone, tablet and foldable · 16 December 2026

**Threshold missed.** [Astra](docs/ui-grade/android-round-31/astra.md) and [Fable](docs/ui-grade/android-round-31/fable.md) found the same major FLOW-01 failure on the [tablet build](docs/ui-grade/android-round-31/BRIEF.md). When the duplicated sync warning disappeared, the bottom of the original Play target overlapped the next Entry’s new Play target. Both reviewers also found that the small queue fraction ignored font scaling on all three layouts (TYPE-03). Neither saw prior scores. Astra reviewed 750 images. Fable opened about 320 and used the Android platform summary without opening the individual app grades. Neon remained unavailable due to quota.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.1 | 8.3 | 45/74 (60.8%) |
| Astra | Tablet | 7.7 | 8.5 | 46/75 (61.3%) |
| Astra | Foldable | 8.3 | 8.6 | 46/75 (61.3%) |
| Fable | Phone | 7.5 | 8.0 | 61/71 (85.9%) |
| Fable | Tablet | 7.2 | 7.9 | 63/73 (86.3%) |
| Fable | Foldable | 7.6 | 8.3 | 63/73 (86.3%) |

Astra also flagged tight onboarding numerals and lengthy selected Playlist summaries on the Fold. Fable found two ways to play the same Episode in detail and large gaps below the phone directories. Both reviews respected the owner’s choice to keep Episode names out of the player.

- The 200% Sleep sheet keeps every preset clear of the separate Custom duration heading and Minutes field. End of Episode now sits with immediate actions. The hidden player edge is gone during selection. Rail labels use the selected text colour from the bottom bar.
- Queue rows share space between the podcast and current marker and reserve the progress baseline. The following Play target stayed at 323 dp on phone and 326.6 dp on Fold during the first playback transition. The tablet showed a temporary connection warning twice, once in each pane. Both panes moved up by 48 dp when the warning cleared. The Play targets maintained their relative spacing. Track the duplicated warning and movement in `pod-apx.4.74`.
- The active Playlist preview follows the current Entry and shows progress. Empty Views leave more room for suggestions. An empty Library explains search and import once. On a wide flat Fold, Entries can replace artwork beside the transport. Queue position distinguishes repeated covers without showing Episode names.
- Switching Entries preserved the earlier row’s measured 37:20 in all three no-cover sequences. Ctrl+P played and paused, then Ctrl+F opened Library Search on each emulator. The separate F9 run recovered the draft after confirmed process death on all three. F6 retained a live process.
- All 600 JVM tests, six verifier tests and 18 emulator tests passed. Lint reported 43 warnings and no errors. The 750 pairs include 177 APKsim, 543 core emulator, nine toolbar and 21 no-cover and shortcut captures. Of 93 anchors, 89 matched within 0.41 dp. Four differed by 48 dp during the tablet warning, so tablet setup and the light Playlist flow use emulator evidence. Production connectivity, real audio, live TalkBack, physical hinges and timed responsiveness remain unverified.

## Android round 30 · phone, tablet and foldable · 16 December 2026

**Threshold missed.** [Astra](docs/ui-grade/android-round-30/astra.md) and [Fable](docs/ui-grade/android-round-30/fable.md) both found a major TYPE-05 failure on the [same build](docs/ui-grade/android-round-30/BRIEF.md). At 200% text, the floating label for custom Sleep duration overlaps the last row of presets on all three targets. Both reviewers capped Typography at 6.9. Neither reported seeing earlier scores. Neon remained unavailable due to quota.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 7.9 | 8.4 | 50/71 (70.4%) |
| Astra | Tablet | 8.2 | 8.6 | 52/73 (71.2%) |
| Astra | Foldable | 8.3 | 8.8 | 52/73 (71.2%) |
| Fable | Phone | 7.6 | 8.2 | 63/72 (87.5%) |
| Fable | Tablet | 7.4 | 7.9 | 65/74 (87.8%) |
| Fable | Foldable | 7.5 | 8.2 | 65/74 (87.8%) |

Astra measured the following Play target moving 25–33 dp when the current Entry changed. Fable observed a sliver of the hidden player below selection, a missing current marker in the preview and a faint selected rail label. Both identified the cost of reused publisher covers for player recognition.

- Tablet and Fold previews now include Episode metadata, Play and Add, and a direct action for empty results. Subscription settings uses sliders. App bars and action surfaces fill their panes while controls stay grouped. The tablet gap from the selected View to its results fell from 110 to 54 dp, keeping a 592 dp reading width.
- The phone shows two complete Episode rows in compact landscape. The dark Search Episodes field arrived unfocused, accepted the deliberate tap and then opened the keyboard. The Playlist editor returned to its original app bar colour after rotation. Undo and Redo describe the resulting Playlist state. Sleep labels distinguish immediately starting presets from custom input.
- The paused current Episode retained the measured 37:20 on all three profiles after reopening. The local hint uses the Episode ID and a fingerprint of the enclosure URL and audio update time. Switching Entries can still leave the earlier row showing the feed length (`pod-apx.4.72`). The initials in the normal fixture are downloaded WebP images. The separate no-cover run verified 1 / 4 and 2 / 4 on fallback tiles while preserving the owner’s decision to omit player names.
- All 598 JVM tests, six verifier tests and 18 emulator tests passed. Lint reported 43 warnings and no errors. A System UI dialog held focus on tablet during the first attempt, which had one timeout. The same installation passed all six on the rerun. The brief links the diagnostic evidence.
- The 741 pairs comprise 177 APKsim, 543 primary emulator, nine toolbar and twelve no-cover captures. The initial comparison used the previous Sleep label. Both runtimes exposed the same new wording. After updating the verifier and checking mixed labels still trigger fallback, all 93 anchors matched within 0.41 dp. All three F9 profiles recovered Outdoors after confirmed process death. F6 retained a live process. Physical hinge use, live TalkBack, production playback and timed responsiveness remain unverified.

## Android round 29 · phone, tablet and foldable · 16 December 2026

**Threshold missed.** [Astra](docs/ui-grade/android-round-29/astra.md) scored all three layouts above 8.0. [Fable](docs/ui-grade/android-round-29/fable.md) scored all three below it on the [same build](docs/ui-grade/android-round-29/BRIEF.md). Neither reported an earlier score exposure or found a major failure. Neon was unavailable due to quota.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.3 | 8.6 | 50/72 (69.4%) |
| Astra | Tablet | 8.4 | 8.7 | 52/74 (70.3%) |
| Astra | Foldable | 8.4 | 8.8 | 52/74 (70.3%) |
| Fable | Phone | 7.4 | 8.0 | 47/71 (66%) |
| Fable | Tablet | 7.0 | 7.4 | 49/73 (67%) |
| Fable | Foldable | 7.3 | 7.9 | 49/73 (67%) |

Both reviews found that placeholder initials obscure which Episode is playing. Astra highlighted Sleep preset intent, generic action names and tablet spacing. Fable highlighted empty previews, duplicate gears, floating bars and the duration change on relaunch. The phone's dark Search Episodes field received focus while the keyboard stayed closed. Astra inspected 729 images and Fable opened 261, using the corresponding trees for additional checks.

- Shared buttons now draw a focus ring using their foreground colour. In `feedback/11a-light-next` and `12-dark-next`, Find Episodes had keyboard focus on every emulator. Its outline against the button fill measured 10.87:1 in light and 5.61:1 in dark. The dark Switch Playlist border measured 5.15:1 against its fill on all three.
- The playing Entry exposes Pause Episode at the previous Play position. Entries keeps transport controls below the queue on the phone and flat Fold, beside it on the tablet. On a separating hinge the queue replaces artwork and the transport stays opposite it. The larger layouts show four playable preview rows in the fixture’s active Playlist. The rail stays enabled while drafting.
- All 596 JVM tests, six verifier tests and 18 emulator tests passed. Lint reported 43 warnings and no errors. On the first phone attempt four tests timed out while an Android System UI dialog held focus. The same APK passed all six after dismissal. The brief preserves the first attempt separately.
- The 729 verified pairs include 177 APKsim images, 543 primary emulator images and nine additional toolbar checks. All 93 comparison anchors matched within 0.41 dp. All targets recovered Outdoors after confirmed process death in F9. F6 retained a process. Physical accessibility, performance, production playback and the paused duration discrepancy remain open.

## Android round 28 · phone, tablet and foldable · 16 December 2026

**Threshold missed.** [Astra](docs/ui-grade/android-round-28/astra.md) scored the phone exactly 8.0. [Fable](docs/ui-grade/android-round-28/fable.md) scored all three layouts below 8.0 on the [frozen build](docs/ui-grade/android-round-28/BRIEF.md). Neon was unavailable due to quota. The milestone requires all nine Overall scores strictly above 8.0 on the same build.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.0 | 8.3 | 45/70 (64.3%) |
| Astra | Tablet | 8.2 | 8.3 | 47/72 (65.3%) |
| Astra | Foldable | 8.2 | 8.6 | 47/72 (65.3%) |
| Fable | Phone | 7.4 | 7.7 | 63/71 (88.7%) |
| Fable | Tablet | 7.1 | 7.5 | 65/73 (89.0%) |
| Fable | Foldable | 7.3 | 7.9 | 65/73 (89.0%) |

Astra opened all 726 captures and Fable opened 319. Both reported no prior score exposure. Both found that KEY-04 (major) capped Interaction & feedback at 6.9 on every target. Astra also applied the APPEAR-04 cap to Color & contrast for the same defect and flagged the Fold’s partially obscured tabletop buttons for live accessibility checks. In the dark Find Episodes captures, sampling the same point inside each button before and after focus confirmed the change from `#434659` to `#535669`, only 1.29:1. The light button estimate was calculated. The dark Switch Playlist menu also blended into its backdrop (APPEAR-10, minor). Fable flagged the Play icon beside a playing Entry, missing transport on the compact Entries page, the disabled rail beside an active directory while drafting, and unused tablet space.

Wide directories now preview the active Playlist, recent Episodes or View results without adding a navigation step. The first-run guide uses the spare pane. On the unfolded display its body text spans 319 dp at normal size and 329 dp at 200%, up from 228 dp at normal size. Hide returned to the View preview. On the tablet and Fold, Redo from scrolled Settings now produces the same Playlist header colour as keyboard Redo (`#FAF8FF`).

The tapped Play control stayed at the same coordinates before playback, while playing and after pausing on all three layouts. Rows below it still moved by up to 33 dp as the current Entry changed. The expanded player’s Episode action includes the publication date where available, preserving the owner’s rule against visible titles. The four Sleep presets, custom duration and End of Episode were visible at 200% on all three targets. Running-timer feedback and the discrepancy between feed and measured duration remain open.

All 594 JVM tests and six capture verifier tests passed. Android lint found 43 warnings and no errors. The phone and Fold each passed six instrumentation tests. Four tablet tests initially timed out while an Android System UI dialog held focus. After dismissal all six passed on the same tablet and APK. The tablet tour restarted with cleared app data. The brief identifies the first attempt separately.

The 726 verified pairs comprise 177 APKsim captures, 540 primary emulator captures and nine toolbar checks. All 93 comparison anchors agreed within 0.41 dp. F9 restored the Outdoors draft after a verified process death on all three targets. F6 retained a live process on each. Keyboard Undo focused New Playlist and toolbar Redo restored Outdoors on every layout. Physical hinge feel, live TalkBack, real-device timing and production playback remain unverified.

## Android round 27 · phone, tablet and foldable · 15 December 2026

**Threshold missed.** [Astra](docs/ui-grade/android-round-27/astra.md) scored every layout above 8.0 and [Fable](docs/ui-grade/android-round-27/fable.md) scored each below it on the [same frozen build](docs/ui-grade/android-round-27/BRIEF.md). Neon was unavailable due to quota. The milestone requires all nine Overall scores **strictly above 8.0 on one build**.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.1 | 8.4 | 43/73 (58.9%) |
| Astra | Tablet | 8.4 | 8.6 | 46/76 (60.5%) |
| Astra | Foldable | 8.2 | 8.6 | 46/76 (60.5%) |
| Fable | Phone | 7.7 | 8.2 | 62/70 (88.6%) |
| Fable | Tablet | 7.3 | 7.7 | 64/72 (88.9%) |
| Fable | Foldable | 7.5 | 8.0 | 64/72 (88.9%) |

Astra opened all 720 images. Fable opened 322 and inspected 543 emulator trees. Both reported no exposure to prior scores. Fable saw that earlier reviews existed. Neither found a major or blocker. The reviewers counted different numbers of applicable and observed checks. Their coverage figures are independent.

- Astra’s only checklist failure was minor TYPE-06 on the Fold. The first-run guide’s body column was 228 dp wide and averaged 31.3 characters per full line. Changing the current Entry moved the Play target 12.5–16.4 dp, while subsequent progress ticks held steady. The evidence did not establish a late shift.
- Fable’s only checklist failure was minor APPEAR-11 on tablet and Fold. After Redo from scrolled Settings, the Playlist bar kept the tint of the page it replaced. Sampling both layouts confirmed `#EFEDF7` in `supplement/*/20-settled` versus `#FAF8FF` in `feedback/05-redo`. The one-line directory prompt left about 60% of the tablet and 49% of the Fold with little useful content.
- Both questioned how to distinguish Episodes with shared artwork and saw limited space for tabletop browsing. The artwork-led design remains an owner decision. Remaining issues include restored media duration, missing Search and playback shortcuts, and movement of the Fold player’s Collapse button.

The 720 verified pairs include 177 APKsim pairs, 534 primary emulator pairs and nine extra toolbar checks on the same devices. Of the 93 comparison anchors, 89 matched within 0.41 dp. The Fold initially reported an 88 px status inset and later 136 px. The light player’s collapse control differed by 49 px and three controls by 24 px. The whole Fold light player flow uses emulator evidence.

The Playlist tab outline against the tab fill measured 5.55:1 at normal and 200% text, 8.98:1 in dark mode and 10.25:1 with increased contrast on each target. Tab and Shift+Tab moved focus independently of the selected tab. Keyboard Undo returned focus to New Playlist on every target. After the snackbar closed, the toolbar offered Redo. Tapping it restored Outdoors on every target. Settings showed all three keyboard commands. At 200% text the two adjacent Switch Playlist choices have about 16 dp between their text boxes.

All 590 JVM tests and six instrumentation tests per emulator passed. Lint reported 42 warnings and no errors. The local draft survived verified process death on each emulator. The dark phone Podcast page still shows focus on Search Episodes with the keyboard closed. The replay still uses one silent MP3 for Episodes with different declared lengths. Live TalkBack, physical hinge use, release performance and production playback remain unverified.

**Follow-up after the freeze.** The working tree now previews Episodes in the spare pane without pushing history or highlighting a directory row. A horizontal divider marks the tabletop fold. The app bar and list save their state together. On both emulators, Redo from scrolled Settings produced the fresh Playlist tint immediately and after settling. The first pass verified 81 screenshot and tree pairs and six instrumentation tests per profile. The final build also separates Latest Episodes from an empty View or Playlist. The playback smoke test and the preview → Episode → Back check passed on tablet and Fold, with six more verified pairs. Local evidence is under `podlist-grading/wide-preview-check/`. All 593 JVM tests passed. Lint reported 43 warnings and no errors. These targeted checks do not count toward the round 27 grades.

## Android round 26 · phone, tablet and foldable · 15 December 2026

**Six of nine scores confirmed above 8.0.** [Astra](docs/ui-grade/android-round-26/astra.md) and [Fable](docs/ui-grade/android-round-26/fable.md) cleared the threshold on all three layouts. Neon was unavailable due to quota. Round 27 supersedes this build. The Android milestone requires Astra, Fable and Neon each to score the phone, tablet and foldable **strictly above 8.0 Overall on the same build**.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.1 | 8.4 | 49/72 (68.1%) |
| Astra | Tablet | 8.4 | 8.7 | 51/74 (68.9%) |
| Astra | Foldable | 8.2 | 8.7 | 51/74 (68.9%) |
| Fable | Phone | 8.4 | 8.7 | 62/72 (86.1%) |
| Fable | Tablet | 8.3 | 8.5 | 64/73 (87.7%) |
| Fable | Foldable | 8.6 | 8.9 | 64/73 (87.7%) |

Astra reviewed all 687 images, inspected selected frames at full resolution and reported no prior score exposure. Fable inspected 165 images. Startup memory exposed earlier phone scores and a target to Fable before grading, so that phone review was only partly blind. Coverage measures the share of applicable checklist items evaluated. Neither reviewer found a blocker.

Both reviewers measured the same Playlist tab focus issue (APPEAR-04). A separate pixel check of `feedback/09-tab` confirmed that the History tab’s focus tint (`#E5E7F9`) measures 1.16:1 against `#FAF8FF`, below the 3:1 target. Fable rated it minor because other controls have clear outlines. Astra rated it major and capped Color & contrast at 6.9 on all three layouts. We prioritized the fix as P1 (`pod-apx.4.64`) because the underline stays on the selected tab and only the tint shows which tab Enter would activate. Both grades stand as submitted.

Astra also recorded a minor KEY-08 failure. Android’s shortcut panel lists Select all, Undo and Redo, which Fable credited. The app has no shortcut reference of its own (`pod-apx.4.65`). Both reviewers noted that Redo loses its visible action when the snackbar disappears. At 200% text the Switch Playlist menu leaves no gap between one Playlist’s count and the next name. The phone’s dark Podcast arrival gives Search Episodes focus with the keyboard closed. The light and enlarged captures show the field unfocused (`pod-apx.4.59`).

The [brief](docs/ui-grade/android-round-26/BRIEF.md) records the APK and manifest hashes. The 687 verified screenshot and tree pairs include 177 from APKsim and 510 from the emulators. All 93 comparison anchors matched within 0.41 dp. No flow required fallback. The phone’s initial status area was clear in this run. The Fold cover probes include dark mode, 200% text, one Search result and a no-match state after the script appended the same query a second time.

All 587 JVM tests passed, including 48 adaptive layout tests. Lint reported 42 warnings and no errors. Six instrumentation tests passed on each emulator. Each local draft survived a verified process kill in F9. F6 retained a live process on each profile. Live TalkBack, hinge ergonomics, production media, external displays and physical performance remain unverified.

Search results now reach the top of the keyboard at y = 1,517 px on the phone, 864 px on the tablet and 1,372 px on the Fold. The two creation forms put their primary actions at matching heights on each device. The tablet player swaps artwork for Entries while Play, Sleep and the seek control stay in place in both themes.

Enter and Redo focus Entries on all three devices. Undo restores the directory but focuses Views on the tablet and Fold, compared with New Playlist on the phone (`pod-apx.4.59`). The difference between the fixture’s measured and declared duration still appears after reopening on all three (`pod-apx.4.63`).

## Android round 25 · phone, tablet and foldable · 15 December 2026

**Below the milestone.** Five of the six available Overall scores exceeded 8.0 on the [same build](docs/ui-grade/android-round-25/BRIEF.md). [Astra](docs/ui-grade/android-round-25/astra.md) cleared the threshold on all three targets. [Fable](docs/ui-grade/android-round-25/fable.md) scored the tablet 7.9. Neon was unavailable due to quota. The milestone requires all nine Overall scores to exceed 8.0 on one build.

| Reviewer | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| Astra | Phone | 8.1 | 8.3 | 46/70 (65.7%) |
| Astra | Tablet | 8.3 | 8.5 | 48/72 (66.7%) |
| Astra | Foldable | 8.2 | 8.6 | 48/72 (66.7%) |
| Fable | Phone | 8.2 | 8.4 | 56/69 (81.2%) |
| Fable | Tablet | 7.9 | 8.1 | 59/71 (83.1%) |
| Fable | Foldable | 8.3 | 8.6 | 59/71 (83.1%) |

Both reviewers saw keyboard focus move to Views on the tablet and Fold after creating a Playlist with Enter. Fable’s only checklist failure was minor, for inconsistent creation actions (FLOW-07). Search lost 152 dp on the phone and 72 dp on larger layouts above the keyboard. Other findings concerned progress visibility and the space used for the tablet player. Fable inspected 207 images and disclosed that a session hook showed earlier phone scores and a target before the review.

Astra inspected all 681 images. The same paused Entry kept its position after reopening, but its displayed duration changed from 37:20 to 45:12. The fixture serves the same 2,240.028-second MP3 for every Episode. The feed declares 2,712 seconds for “The quiet edge of the solar system”. Media3 measures the file during playback. A paused restore skips preparation to avoid network traffic and falls back to the feed. This reproduces a discrepancy when metadata and media disagree, with no evidence of lost listening time.

All three emulators passed six instrumentation checks, recovered a draft after verified process death and showed the directory after Undo and the restored Playlist after Redo. On the phone, opening a Podcast in dark mode kept the keyboard closed until the separate Search Episodes tap. An additional input check filtered five Episodes to one for “Voyager”. A field may still receive pane focus.

The 681 image and tree pairs include 177 from APKsim and 504 from Android emulators. Of 93 reference measurements, 89 matched within 0.41 dp. The other four triggered emulator fallback for the entire phone light player flow. The system clock and icons appear clipped on the initial emulator run. The collapse button began 24 dp above its APKsim position. In a separate 44-pair control after appearance changes and rotation it returned to within one pixel. The cause remains unresolved. No physical hinge, live TalkBack or release performance claim follows from these captures.

## Android round 24 · diagnostic capture · 15 December 2026

We withheld this build from grading. The phone returned to the Playlist directory after Undo, but opening a previously visited Podcast still raised the keyboard. In the dark F2 sequence the emulator reported the keyboard open both before and after the explicit Search Episodes tap. The original value-based field started a text-input session on pane focus despite the keyboard option. A regression test reproduced that behaviour and passed with the state-based field in the next build.

The diagnostic APK (`eb2b82095f7a3798714d6e5476292b771eca2edd9a80cff5a0ce19f1e9b89088`) produced 681 local image and tree pairs under `podlist-grading/android-24`. All 93 reference comparisons were within 0.41 dp. Six instrumentation tests passed on each emulator. All three restored a draft after process death, returned to the directory after Undo and restored the Playlist after Redo.

## Android round 23 · phone, tablet and foldable · 15 December 2026

**The milestone remains open.** Each of Astra, Fable and Neon must score every target above 8.0 Overall on the same build. Two of the six reported scores clear the threshold. Astra’s 8.0 on phone falls short, as do all three of Fable’s scores. Neon hit its provider quota. The newer review build superseded this retry.

| Report | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| [Astra](docs/ui-grade/android-round-23/astra.md) | Phone | 8.0 | 8.5 | 53/73 (72.6%) |
| [Astra](docs/ui-grade/android-round-23/astra.md) | Tablet | 8.4 | 9.0 | 54/74 (73.0%) |
| [Astra](docs/ui-grade/android-round-23/astra.md) | Foldable | 8.2 | 8.9 | 54/74 (73.0%) |
| [Fable](docs/ui-grade/android-round-23/fable.md) | Phone | 7.6 | 8.2 | 45/68 (66.2%) |
| [Fable](docs/ui-grade/android-round-23/fable.md) | Tablet | 7.8 | 8.2 | 48/72 (66.7%) |
| [Fable](docs/ui-grade/android-round-23/fable.md) | Foldable | 7.9 | 8.4 | 48/72 (66.7%) |

Both reviewers found the missing phone directory after Undo and cramped text on the enlarged Fold. Fable also found Search Episodes taking focus when reopening a podcast on the phone, capping Consistency & polish at 6.9. Both dark-mode scripts tap the directory row once. Both trees show focus in the editor and the emulator shows the keyboard. Fable disclosed seeing a startup memory preview with earlier phone scores, without opening any prior reports.

The [review brief](docs/ui-grade/android-round-23/BRIEF.md) identifies the APK and 658 screenshot and tree pairs. All 93 comparisons between APKsim and the emulators agreed within 0.41 dp. Each emulator restored a draft after confirmed process death, rejected a duplicate name, accepted the correction and demonstrated Undo and Redo. On the phone, Undo removed the Playlist but left the directory offscreen. A separate Compose test reproduced the missing directory when the route change cancelled the return animation.

All five instrumentation tests passed on each emulator. On the Fold, a launcher dialog held focus during the first run. A second run exposed a single-root assumption in the test logger. The original tests passed in touch mode. Logging all roots allowed the same assertions to pass in keyboard mode. Physical hinge use, live TalkBack and timed performance remain unverified.

## Android round 22 · phone, tablet and foldable · 15 December 2026

All three independent [round 22 audits](docs/ui-grade/android-round-22/BRIEF.md) are complete. **The milestone remains open.** Astra, Fable and Neon must each score the same build **above 8.0 Overall** on phone, tablet and foldable. All nine scores must pass individually. Five passed in round 22. Fable gave foldable 8.0, and Neon gave phone 7.8, tablet 7.7 and foldable 7.6. No reviewer confirmed a major checklist failure or blocker. The longer-term 9.0 goal remains separate.

| Report | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| [Astra](docs/ui-grade/android-round-22/astra.md) | Phone | 8.2 | 8.5 | 51/75 (68.0%) |
| [Astra](docs/ui-grade/android-round-22/astra.md) | Tablet | 8.5 | 8.8 | 52/76 (68.4%) |
| [Astra](docs/ui-grade/android-round-22/astra.md) | Foldable | 8.1 | 8.6 | 52/76 (68.4%) |
| [Fable](docs/ui-grade/android-round-22/fable.md) | Phone | 8.3 | 8.9 | 50/71 (70.4%) |
| [Fable](docs/ui-grade/android-round-22/fable.md) | Tablet | 8.1 | 8.6 | 54/74 (73.0%) |
| [Fable](docs/ui-grade/android-round-22/fable.md) | Foldable | 8.0 | 8.8 | 54/74 (73.0%) |
| [Neon](docs/ui-grade/android-round-22/neon.md) | Phone | 7.8 | 8.1 | 50/70 (71.4%) |
| [Neon](docs/ui-grade/android-round-22/neon.md) | Tablet | 7.7 | 8.0 | 53/72 (73.6%) |
| [Neon](docs/ui-grade/android-round-22/neon.md) | Foldable | 7.6 | 8.2 | 53/72 (73.6%) |

All three reviewers flagged the duplicate zero on the one-minute Listening stats chart and tight spacing in tabletop or enlarged layouts. Fable and Neon identified inconsistent first-run terminology and different left margins above and below the fold. Neon also found that top-bar tooltips covered focus outlines and the tablet selection bar blended into selected rows. Astra identified premature drag feedback in source. No failed drag was captured. The cause of the first Entry's movement when playback starts remains uncertain.

Two evidence clarifications apply. The Fold Library frame labelled `behaviour/07-0-book` shows tabletop. Use `probes/01b-half-open` for book posture. A pixel recount in `probes/02-f7-02-selected` on each profile gives 7.24:1 for metadata text and 4.39:1 for the progress track against the same selected background. Those readings cover different elements.

The phone landscape draft shows the full Name label at 18.3dp, up from 9.1dp. The field and both actions clear the keyboard. The keyboard still covers the Library rail item. On the tablet, the gap from Commute to its Switch action fell from 1,002dp to 394dp at normal size and from 842dp to 264dp at 200% type. On the tabletop Fold, the first Episode's Add and Play Now controls are fully visible below the hinge before and after scrolling. All three profiles recovered the draft in F9 after the process stopped. In F6 the original process was still running.

All 566 JVM tests, 15 emulator tests and five capture verifier tests passed. Lint reported 43 warnings and no errors. Of 616 verified screenshot and tree pairs, 177 came from APKsim and 439 from API 36 emulators. The light Library tour needed a replay because the runner looked for Library in a stale menu tree. The Fold replay used the opposite flat orientation. Two of 93 measurements differed by 15.59dp, so all nine frames for that flow use emulator evidence. The other 91 matched within a pixel. This run retained the full emulator tours and provides no measured time saving.

**Changes awaiting review.** Since round 22, the chart omits fractional midpoint ticks on the whole-minute axis, drag feedback waits for a committed move, and welcome and Playlist wording is consistent. Top-bar tooltips open below their controls. A divider separates selection actions from the list. Both tabletop panes share a width. When three destinations fit above the hinge, the rail frees the lower pane for Episodes. A compact landscape keyboard hides the rail until dismissal. The flat inner display gives more width to Episode titles, and the wide View editor puts the count beside its actions. An empty Library omits Refresh all feeds.

Both debug APKs built. All 577 JVM tests passed, including 38 adaptive layout tests. The five capture verifier tests passed. Android lint reported 42 warnings and no errors. These changes have no new emulator captures or independent scores yet. Hardware input, TalkBack, physical hinge usability, release performance and production playback still need verification.

## Android round 21 · phone, tablet and foldable · 15 December 2026

All three independent audits of the [round 21 build](docs/ui-grade/android-round-21/BRIEF.md) are complete. Only Astra and Neon on tablet scored above 8.0. No layout cleared all three reviews.

| Report | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| [Astra](docs/ui-grade/android-round-21/astra.md) | Phone | 7.8 | 6.9 | 49/73 (67.1%) |
| [Astra](docs/ui-grade/android-round-21/astra.md) | Tablet | 8.1 | 8.5 | 51/75 (68.0%) |
| [Astra](docs/ui-grade/android-round-21/astra.md) | Foldable | 7.7 | 8.4 | 51/75 (68.0%) |
| [Fable](docs/ui-grade/android-round-21/fable.md) | Phone | 7.9 | 8.2 | 52/73 (71.2%) |
| [Fable](docs/ui-grade/android-round-21/fable.md) | Tablet | 7.7 | 8.1 | 56/76 (73.7%) |
| [Fable](docs/ui-grade/android-round-21/fable.md) | Foldable | 7.6 | 8.0 | 56/76 (73.7%) |
| [Neon](docs/ui-grade/android-round-21/neon.md) | Phone | 7.9 | 6.9 | 64/74 (86.5%) |
| [Neon](docs/ui-grade/android-round-21/neon.md) | Tablet | 8.1 | 8.1 | 64/76 (84.2%) |
| [Neon](docs/ui-grade/android-round-21/neon.md) | Foldable | 7.4 | 6.9 | 64/76 (84.2%) |

All three reviewers saw the phone's Name label clipped by about half in landscape. Astra and Neon capped Platform fit for this. Fable passed WIN-03 because the text, caret and actions remained visible. All three saw no Episode in the 150 dp tabletop list even after a short scroll. Neon also capped foldable Platform fit for this. Astra and Fable found the tablet Entries list too wide. The gap from Commute to its Switch action measured 1,002 dp. The reviewers also flagged identical menu names in adjacent panes, inconsistent capitalization, a heavy seek track and cramped Entry titles at 200% type.

One source correction to Neon's KEY-08 finding applies to all three layouts. [MainActivity](apps/android/app/src/main/kotlin/app/podlist/MainActivity.kt#L94) already registers Select All, Undo and Redo with Android's keyboard shortcut panel. The captures did not show the panel. The table retains each reviewer's original scores and coverage.

The new build changes compact landscape navigation and editing, hinge layout, rail selection, player spacing, input handling and control contrast. All 560 JVM tests passed, including 28 adaptive layout tests. Lint reported 43 warnings and no errors. Each of the three API 36 profiles passed five instrumentation tests and recovered its local draft after verified process death.

This review uses 177 new APKsim pairs and 412 new emulator pairs from the same APK. Of the emulator captures, 247 cover platform behaviour, 36 are paired references and 129 are supporting controls. All 93 control measurements agreed within one physical pixel. The phone selection and Playlist history sequences used a fresh connection after the first attempt remained in a draft. The moving player lacked a stable still at F1 step 13, so the review includes a paused sequence and a separate playing sequence. Physical input, hinge feel, TalkBack, release performance and production playback remain unverified.

## Android round 21 · hybrid capture pilot

The [capture pilot](docs/ui-grade/android-round-21/README.md) paired 177 new APKsim screenshots and Compose trees with the same build's frozen API 36 emulator evidence. All 93 control comparisons across 36 reference screens were within one physical pixel. The emulator remains authoritative for system bars, keyboard, 200% text, input, lifecycle and fold transitions. This was a capture-method check on the round 20 build. No new grades were assigned.

## Android round 20 · phone, tablet and foldable

The [joint audit brief](docs/ui-grade/android-round-20/BRIEF.md) uses one debug APK on API 36 and 409 screenshot and accessibility-tree pairs. Each profile passed four UI stability tests and one sheet feedback test. The earlier rounds below cover the phone only.

All three independent reviews are complete (`pod-apx.33`). None of the nine Overall scores exceeded 8.0. Every reviewer scored Platform fit at 6.9 or lower on all three targets. No reviewer confirmed a blocker. Keyboard-only operation and drop reversal remain unverified.

Grades are out of ten. Coverage counts applicable checklist items with a pass or fail verdict. Each reviewer decided which of the 81 checks applied. The table uses their raw counts, rounded to one decimal place.

| Report | Target | Overall | Platform fit | Coverage |
| --- | --- | ---: | ---: | ---: |
| [Astra](docs/ui-grade/android-round-20/astra.md) | Phone | 7.1 | 6.9 | 46/77 (59.7%) |
| [Astra](docs/ui-grade/android-round-20/astra.md) | Tablet | 6.8 | 6.8 | 48/77 (62.3%) |
| [Astra](docs/ui-grade/android-round-20/astra.md) | Foldable | 7.0 | 6.9 | 48/77 (62.3%) |
| [Fable](docs/ui-grade/android-round-20/fable.md) | Phone | 7.3 | 6.9 | 49/75 (65.3%) |
| [Fable](docs/ui-grade/android-round-20/fable.md) | Tablet | 6.7 | 6.9 | 50/76 (65.8%) |
| [Fable](docs/ui-grade/android-round-20/fable.md) | Foldable | 7.1 | 6.9 | 50/76 (65.8%) |
| [Neon](docs/ui-grade/android-round-20/neon.md) | Phone | 7.4 | 6.9 | 42/70 (60.0%) |
| [Neon](docs/ui-grade/android-round-20/neon.md) | Tablet | 6.7 | 6.5 | 42/70 (60.0%) |
| [Neon](docs/ui-grade/android-round-20/neon.md) | Foldable | 7.0 | 6.9 | 42/70 (60.0%) |

### Findings checked against the captures

All three reviewers found the same two highest-priority problems. The landscape phone keyboard hides the Playlist editor (`pod-apx.4.43`). On tablet and foldable, the system gesture handle crosses the mini player's Play/Pause target (`pod-apx.4.44`). The captures show the overlap, but no missed tap. Drafts survived phone and tablet rotation, folding and reopening, and verified process death on all three profiles.

- **Navigation and input.** Opening an Episode clears the parent podcast's selected state on both wider layouts. Injected Ctrl+A leaves one Episode selected on all three targets. Secondary click opens an Episode on both wider layouts. Track these under `pod-apx.4.45` through `pod-apx.4.47`. The OPML drop gap is based on source inspection (`pod-apx.4.49`).
- **Contrast.** All three found legible enabled text. Fable passed APPEAR-04. Astra and Neon also measured the inactive seek track at 1.17:1 in light and 1.84:1 in dark. Keep the failure for the actionable track because the Android guide requires 3:1 for essential non-text detail (`pod-apx.4.48`).
- **Rail and folds.** The Subscriptions heading shifts 80 dp when selection removes the rail. Neon counted a stability failure and Fable treated it as user-triggered. Keep the layout issue either way. At 200% the rail grows to about 98 dp and the label reaches its edge. There is still a gap before Default. In `fold/behaviour/03-1-tabletop`, the tree includes both Episode and Entries, with just 7 px of each visible. The first Play Now target crosses the fold midpoint in `07-1-tabletop`. See `pod-apx.4.50` and `pod-apx.4.51`.
- **Sizing and context.** Sleep repeats its heading and stretches a short numeric field. On tablet the Name field, Search Episodes and the Episode page's Play Now button each span 732 dp. On the landscape phone only 28 px of Search Episodes are visible, with no Episode row. The Add to a Playlist sheet omits the Episode title. See `pod-apx.4.52` through `pod-apx.4.55`.

### Evidence limits

Fable opened 133/133 phone, 74/135 tablet and 66/141 foldable screenshots and used the UI trees alone for the remaining 136 captures. Hardware checks still need to establish physical keyboard and pointer behaviour, TalkBack traversal around the clipped Fold search result, the seek control's effective touch area and physical hinge usability.

The demo Episode lists 45:12, while the silent file measures about 37:20. The mismatch needs a real-media check before drawing conclusions about playback. Timed interactions and release performance remain unmeasured. The separate [APKsim trial](apps/android/README.md#quick-layout-checks-with-apksim) did not contribute to these grades.

## Native iPhone

iPhone work is paused. The [iPhone functional tour](docs/ui-grade/iphone-tour.md) records the 14 December 2026 simulator checks for [the four-tab design](docs/design/iphone.md). The [original parity review](docs/ui-grade/iphone-parity.md) predates that implementation. Independent grading and physical-device evaluation are still open. The Android and Mac scores below apply only to those clients.

## Android phone

Graded as its own target against the guide's Android phone signals, with two fresh independent graders on one brief. Evidence: every screen on the emulator in light, dark and 200% text.

| Round | Date | Commit | Opus | Codex | Reports |
|---|---|---|---|---|---|
| 1 | 9 Nov 2026 | 456f192 | 6.5 | 6.4 | `docs/ui-grade/android-round-1.md`, `docs/ui-grade/android-round-1-codex.md` |
| 2 | 9 Nov 2026 | cccd2e5 | 7.0 | 6.7 | `docs/ui-grade/android-round-2.md`, `docs/ui-grade/android-round-2-codex.md` |
| 3 | 9 Nov 2026 | ac062d3 | 7.6 | 7.5 | `docs/ui-grade/android-round-3.md`, `docs/ui-grade/android-round-3-codex.md` |
| 4 | 9 Nov 2026 | 91e5def | 7.8 | 6.8 | `docs/ui-grade/android-round-4.md`, `docs/ui-grade/android-round-4-codex.md` |
| 5 | 10 Nov 2026 | 9c7713d | 7.4 | 6.9 | `docs/ui-grade/android-round-5.md`, `docs/ui-grade/android-round-5-codex.md` |
| 6 | 10 Nov 2026 | 17bc122 | 7.8 | 6.9 | `docs/ui-grade/android-round-6.md`, `docs/ui-grade/android-round-6-codex.md` |
| 7 | 10 Nov 2026 | ffd096c | 8.1 | 6.9 | `docs/ui-grade/android-round-7.md`, `docs/ui-grade/android-round-7-codex.md` |
| 8 | 10 Nov 2026 | a5aa0b7 | 7.9 | 6.9 | `docs/ui-grade/android-round-8.md`, `docs/ui-grade/android-round-8-codex.md` |
| 9 | 10 Nov 2026 | 0e76665 | 8.2 | 8.4 | `docs/ui-grade/android-round-9.md`, `docs/ui-grade/android-round-9-codex.md` |
| 10 | 10 Nov 2026 | 3d26159 | 8.4 | 8.3 | `docs/ui-grade/android-round-10.md`, `docs/ui-grade/android-round-10-codex.md` |
| 11 | 10 Nov 2026 | 5441d0b | 7.9 | 8.6 | `docs/ui-grade/android-round-11.md`, `docs/ui-grade/android-round-11-codex.md` |
| 12 | 11 Nov 2026 | 7481dda | 8.2 | 8.5 | `docs/ui-grade/android-round-12.md`, `docs/ui-grade/android-round-12-codex.md` |
| 13 | 11 Nov 2026 | 372c52b | 7.9 | 6.9 | `docs/ui-grade/android-round-13.md`, `docs/ui-grade/android-round-13-codex.md` |
| 14 | 11 Nov 2026 | 23af8c2 | 8.0 | 8.5 | `docs/ui-grade/android-round-14.md`, `docs/ui-grade/android-round-14-codex.md` |
| 15 | 11 Nov 2026 | f29a9d6 | 8.4 | 8.5 | `docs/ui-grade/android-round-15.md`, `docs/ui-grade/android-round-15-codex.md` |
| 16 | 11 Nov 2026 | dbda082 | 8.5 | 8.7 | `docs/ui-grade/android-round-16.md`, `docs/ui-grade/android-round-16-codex.md` |
| 17 | 11 Nov 2026 | 6c39153 | 8.5 | 8.7 | `docs/ui-grade/android-round-17.md`, `docs/ui-grade/android-round-17-codex.md` |
| 18 | 11 Nov 2026 | e5a86cf | 8.2 | 8.8 | `docs/ui-grade/android-round-18.md`, `docs/ui-grade/android-round-18-codex.md` |
| 19 | 11 Nov 2026 | 5cee7d0 | 8.4 | 6.9 | `docs/ui-grade/android-round-19.md`, `docs/ui-grade/android-round-19-codex.md` |

Round 1's failures were fixed in pod-apx.4.15; the owner then removed the confirmation before Delete Playlist. Round 2's were fixed in pod-apx.4.17, including multi-step Undo and Redo. Round 3's were fixed in pod-apx.4.19, round 4's in pod-apx.4.21, round 5's in pod-apx.4.23 and round 6's in pod-apx.4.25. Rounds 4 to 6 marked the confirmation before Unsubscribe as DLG-01, which capped Overall at 8.9; for round 7 the owner replaced it with two taps on the same control (pod-apx.4.26), along with explicit rename and unique names. Round 7's Codex 6.9 is a cap from one blocker (the first-run server address is lost on Back). Round 7's were fixed in pod-apx.4.27; hiding the selection actions behind one Actions menu in that fix cost both graders a CTRL-06 major in round 8, and Codex capped round 8 at 6.9 for New View drafts that Back left unreachable. Round 8's were fixed in pod-apx.4.28. Round 9 has no blocker from either grader; Opus's 8.2 is held by one major (action labels breaking mid-word at 200% text). Round 9's were fixed in pod-apx.4.29. In round 10 Opus found no checklist failure; Codex found two download-control majors (indeterminate notification progress, an unexplained whole-number limit). Round 10's were fixed in pod-apx.4.30. In round 11 Codex found only minors (8.6); Opus capped Platform fit for two missing commands, Select all (EDIT-02) and sharing a podcast (EDIT-05). Round 11's were fixed in pod-apx.4.31 (its first capture caught a regression, every list merged into one TalkBack node, fixed before grading). Round 12: Opus two minors, Codex one major (Podcast page action errors shown away from the Episode). Both graders still mark stability and response times N/O because there is no scripted flow run. Round 12's were fixed in pod-apx.4.32, and round 13 is the first graded with the instrumented flow run (pod-apx.4.33): Codex scored stability 8.8 but found a Rename draft cleared before its edit commits (DATA-01 blocker, from code); Opus paired flow-run rows by hand and found the Podcast page's Subscribe control moving on completion (FLOW-01 major, stability 6.5). Round 13's were fixed in pod-apx.4.35. Round 14 is the first with no blocker or major from either grader (Opus 8.0, four minors; Codex 8.5, two minors; stability 7.8 and 8.3). Round 14's were fixed in pod-apx.4.36. Round 15: Opus 8.4 with no checklist failure; Codex 8.5 with one major (DATA-06: batch selection and the stats date don't survive a fresh launch); stability 8.4 from both. Round 15's were fixed in pod-apx.4.37. Round 16: Opus 8.5 with no checklist failure, Codex 8.7 with one minor (Podcast rows jump when loading ends); stability 8.7. Round 16's were fixed in pod-apx.4.38. Round 17 held at Opus 8.5 (two minors) and Codex 8.7 (only the owner-kept KEY-08); stability 8.6 and 8.8. The remaining gap is visual finishing, and part of Clarity is held by owner decisions (no names on the players). Round 17's were fixed in pod-apx.4.39. Round 18: Codex 8.8 (only KEY-08); Opus 8.2, capped by one major (DATA-04: Discard draft on New View and the server form can't be undone). The owner set rounds 18 and 19 as the last before moving to the Mac app unless 9.0 is reached. Round 18's were fixed in pod-apx.4.40.

**Where the Android phone stands after round 19.** Neither grader reached 9.0, so per the owner's rule grading stops here and work moves to the Mac app (pod-apx.5). Opus scored 8.4 with no checklist failure. Codex scored every category but one between 7.8 and 9.1 and capped Overall at 6.9 for one AX-01 blocker: in the captured accessibility tree the mini player's skip buttons are tappable nodes whose names sit on a child node. On the device the names are present ("Back 15 seconds", "Forward 30 seconds") one level below the tappable node, and the app's Compose semantics test passes; Opus judged it a capture artefact. It is filed as pod-apx.4.41 so the tappable node carries its own name. Across rounds 14 to 19, without single-failure caps, both graders sat between 8.0 and 8.8, with stability 8.3 to 8.8 from the flow run. What remains is visual finishing, Clarity costs of owner decisions (no names on the players, the green check doing double duty, the shortcut list), and evidence only a release build on a real phone can give (RESP-01, FOOT-02, live TalkBack, keyboard).

## Mac app

**[Round 29 · 27 December 2026](docs/ui-grade/mac-round-29/README.md)** is the final Mac grade for this pass. Opus scored 7.6, Astra 6.9 and Neon 7.8. All four native UI cases passed. Stability scored at least 8.2 in both appearances. The scores apply to the build before the menu, sheet, player and contrast fixes.

**[Round 28 · 27 December 2026](docs/ui-grade/mac-round-28/README.md)** was withheld from grading. In both appearances ⌘F left focus in the local filter. Light also lost the expected Commute row after the menu capture.

**[Round 27 · 27 December 2026](docs/ui-grade/mac-round-27/README.md)** scored 7.3 from Opus, 6.9 from Astra and 7.1 from Neon. Stability scored 8.2–8.5 in both appearances. The remaining concerns include response time, command coverage, the Details title at minimum width and contrast.

**[Round 26 · 27 December 2026](docs/ui-grade/mac-round-26/README.md)** scored 7.5 from Opus, 6.6 from Astra and 7.4 from Neon. The player controls grew and restored Entries kept the Inspector open. Pending edits, navigation from the Episode menu, the Played state and wrapping at minimum width remained open.

**[Round 25 · 27 December 2026](docs/ui-grade/mac-round-25/README.md)** scored 7.3 from Opus, 6.8 from Astra and 7.4 from Neon. Search stayed available during delayed Undo. Reviewers flagged small player controls, the Played accessibility state, Episode menu coverage and Dark Settings contrast.

**[Round 24 · 27 December 2026](docs/ui-grade/mac-round-24/README.md)** evaluated the original merged Mac app at `2cb8fe03`. [Opus](docs/ui-grade/mac-round-24/opus.md) scored it 6.7, [Astra](docs/ui-grade/mac-round-24/astra.md) 6.5 and [Neon](docs/ui-grade/mac-round-24/neon.md) 6.7. All three flagged toolbar overflow, movement of controls and text contrast. The [brief](docs/ui-grade/mac-round-24/BRIEF.md) stopped at recommendations. The preceding Mac scores were 7.3 and 6.9. The December 19 scores of 8.2–8.5 cover Android.

### Mac rounds 1–23

The native SwiftUI app (`apps/apple`, ADR 0011), graded as its own target against the guide's Mac signals, with two fresh independent graders on one brief (Opus, and Codex gpt-6.1-sol at high reasoning). Evidence for round 1: the development bundle on the demo server, every screen in light and Dark (Appearance setting) at 2× with its accessibility tree, and the menu bar with shortcuts, captured with throwaway accessibility scripts. From round 2 captures come from a standard XCUITest UI test target (pod-apx.5.19).

| Round | Date | Commit | Opus | Codex | Reports |
|---|---|---|---|---|---|
| 1 | 13 Nov 2026 | 1d0e63c | 5.6 | 6.7 | `docs/ui-grade/mac-round-1.md`, `docs/ui-grade/mac-round-1-codex.md` |
| 2 | 15 Nov 2026 | 548ae31 | 5.4 | 6.8 | `docs/ui-grade/mac-round-2.md`, `docs/ui-grade/mac-round-2-codex.md` |
| 3 | 15 Nov 2026 | 02ea2d2 | 6.2 | 6.8 | `docs/ui-grade/mac-round-3.md`, `docs/ui-grade/mac-round-3-codex.md` |
| 4 | 15 Nov 2026 | c4e05eb | 6.7 | 8.0 | `docs/ui-grade/mac-round-4.md`, `docs/ui-grade/mac-round-4-codex.md` |
| 5 | 16 Nov 2026 | 6ffd0da | 6.9 | 6.8 | `docs/ui-grade/mac-round-5.md`, `docs/ui-grade/mac-round-5-codex.md` |
| 6 | 16 Nov 2026 | 2d7c741 | 6.9 | 6.8 | `docs/ui-grade/mac-round-6.md`, `docs/ui-grade/mac-round-6-codex.md` |
| 7 | 16 Nov 2026 | e910633 | 6.9 | 7.6 | `docs/ui-grade/mac-round-7.md`, `docs/ui-grade/mac-round-7-codex.md` |
| 8 | 16 Nov 2026 | 9b842c7 | 7.0 | 8.5 | `docs/ui-grade/mac-round-8.md`, `docs/ui-grade/mac-round-8-codex.md` |
| 9 | 16 Nov 2026 | 7ec2bf5 | 6.8 | 6.9 | `docs/ui-grade/mac-round-9.md`, `docs/ui-grade/mac-round-9-codex.md` |
| 10 | 16 Nov 2026 | 3901092 | 6.3 | 6.9 | `docs/ui-grade/mac-round-10.md`, `docs/ui-grade/mac-round-10-codex.md` |
| 11 | 16 Nov 2026 | 131bdf3 | 7.3 | 8.5 | `docs/ui-grade/mac-round-11.md`, `docs/ui-grade/mac-round-11-codex.md` |
| 12 | 16 Nov 2026 | 0652f0b | 6.9 | 6.9 | `docs/ui-grade/mac-round-12.md`, `docs/ui-grade/mac-round-12-codex.md` |
| 13 | 17 Nov 2026 | a13f92a | 7.4 | 7.8 | `docs/ui-grade/mac-round-13.md`, `docs/ui-grade/mac-round-13-codex.md` |
| 14 | 17 Nov 2026 | 6bd275a | 7.3 | 7.9 | `docs/ui-grade/mac-round-14.md`, `docs/ui-grade/mac-round-14-codex.md` |
| 15 | 17 Nov 2026 | db60021 | 7.5 | 8.5 | `docs/ui-grade/mac-round-15.md`, `docs/ui-grade/mac-round-15-codex.md` |
| 16 | 17 Nov 2026 | 03531ff | 7.3 | 7.8 | `docs/ui-grade/mac-round-16.md`, `docs/ui-grade/mac-round-16-codex.md` |
| 17 | 17 Nov 2026 | 1e61eea | 6.9 | 6.9 | `docs/ui-grade/mac-round-17.md`, `docs/ui-grade/mac-round-17-codex.md` |
| 18 | 17 Nov 2026 | 6617f57 | 7.4 | 6.8 | `docs/ui-grade/mac-round-18.md`, `docs/ui-grade/mac-round-18-codex.md` |
| 19 | 21 Nov 2026 | f166ec9 | 6.9 | 6.9 | `docs/ui-grade/mac-round-19.md`, `docs/ui-grade/mac-round-19-codex.md` |
| 20 | 23 Nov 2026 | faa47e0 | 7.4 | 6.9 | `docs/ui-grade/mac-round-20.md`, `docs/ui-grade/mac-round-20-codex.md` |
| 21 | 23 Nov 2026 | 7997de0 | 7.6 | 6.9 | `docs/ui-grade/mac-round-21.md`, `docs/ui-grade/mac-round-21-codex.md` |
| 22 | 23 Nov 2026 | 2e8917f | 7.3 | 6.9 | `docs/ui-grade/mac-round-22.md`, `docs/ui-grade/mac-round-22-codex.md` |
| 23 | 24 Nov 2026 | a0ec64b | 7.3 | 6.9 | `docs/ui-grade/mac-round-23.md`, `docs/ui-grade/mac-round-23-codex.md` |

**Owner decision update, 15 Nov 2026:** APPEAR-02 is no longer a retained
exception. The Mac adopts the system accent convention: PodList blue is the
bundle's Multicolor accent; other choices in System Settings › Appearance win.
The bottom player (WIN-05), Appearance setting (SET-02) and deferred Spotlight
(SYS-05) remain recorded decisions. The reports below describe their captured builds.

Round 1 (screens captured at 33f92f4; 1d0e63c adds non-visual fixes only). Both graders found the same two blockers, which cap Platform fit and Interaction at 4.9: the five selection-toolbar buttons are all named "Play Now" for VoiceOver (AX-01), and many commands exist only in the window, not the menu bar (MENU-02: Subscribe/Unsubscribe, Subscription settings, Download Rules, Restore, Rewind to Here, Clear on Played, Share). Opus scored lower mainly on Color (4.6): the fixed brand accent is about 2:1 against Dark backgrounds (APPEAR-04), with no dark variant (APPEAR-03), and Listening stats ignores the Dark setting (APPEAR-01). Shared majors: menu items that disappear instead of dimming, no Spelling or Substitutions menus, ⌘←/⌘→ taken from text fields, few Episode shortcuts, ⌘. stopping playback inside sheets, stacked and oversized sheets, a fixed-size Settings window, no sidebar context menus, reorder-only drag, nothing restored on relaunch, placeholder-only fields, locale-unaware number fields, no Spotlight indexing, no way to enlarge text, and the sidebar losing its selection on All Views and Podcast pages. Codex alone: text Undo/Redo lose their action names (EDIT-01), General Settings errors show in the Library window (DATA-05), and the Appearance setting duplicates the system preference (SET-02, kept by the owner). Owner decisions recorded, not targeted: the bottom player bar (WIN-05), and the Appearance setting with Light, Dark and follow macOS (SET-02; owner, 15 Nov). Fixes are filed under pod-apx.5 (label `ui-grade`), starting with AX-01 and MENU-02, then the Dark accent.

Round 2 is the first graded from the standard XCUITest tour (`apps/apple/scripts/ui-tour.sh`), run in a throwaway Tart macOS 27.2 VM: 35 states in Light and Dark with accessibility snapshots and the menu bar (XCUITest cannot read shortcuts, so graders read them from code). It grades all round-1 fixes plus Liquid Glass, App Intents extras and text size. Opus 5.4 (no blocker; Consistency 4.4 caps Overall): the Playlist header still jumps ~130 pt between sections because the "Playlist section" label collapses (FLOW-01), status messages aren't announced to VoiceOver (FLOW-02), Rename doesn't focus its field (KEY-04), History empty state and Now Playing clip at the default size (WIN-03), Dark selected-segment, "Subscribed" and red error text contrast (APPEAR-04). Codex 6.8, capped by one MENU-02 blocker (download cancel/remove and Rename lack menu equivalents); majors for optional View fields without labels (CTRL-03), no scroll/pane-width restoration (DATA-06), drops that don't select their result or honour Option-copy (DRAG-06, DRAG-02), Trash rows without context menus (PTR-01), Light validation and secondary text contrast (APPEAR-04). Both: shortcuts all use ⌃⌘ (KEY-03) and Now Playing is a blocking sheet (DLG-08). Collapsed, doubled number fields (CTRL-04) and the lingering "View edits cancelled" notice were fixed after the capture (pod-apx.5.39, .40). Owner decisions recorded, not targeted: bottom player (WIN-05), Appearance setting (SET-02), Spotlight deferred (SYS-05).

Round 3 grades all round-2 fixes plus three app bugs the tour itself caught before grading (section control overlapping its neighbours, sidebar opening at ~140 pt, every button in Now Playing's Episode Details named "Episode Inspector"). Opus 6.2 (from 5.4), Codex 6.8 (categories up across the board: Typography 8.1, Hierarchy 7.7, Consistency 7.7, Clarity 8.0), both capped by one shared blocker: Delete Permanently (and, per Codex, Mark All Played) has no menu-bar equivalent (MENU-02). Majors: Space and the Controls item play the selected Episode instead of pausing whenever a row is selected, and Pause has no menu item (MENU-03, Opus); Esc doesn't close Subscription Settings or Getting Started (DLG-04, Opus); the sidebar font ignores the system sidebar-size setting (SIDE-06, Opus); Light secondary text at 3.95:1 (Opus) and Dark default-button labels at 2.07:1 (Codex) (APPEAR-04); raw error strings (COPY-02, Opus); the fixed Playlist header doesn't fit the narrowest supported width (WIN-03, Codex); sidebar width not restored (DATA-06, both; removed deliberately to fix the sidebar width, pod-apx.5.51). Also: the Inspector shows only the first Episode of a multi-selection; the Podcast page has no Back control. Owner decisions recorded, not targeted: WIN-05, SET-02, SYS-05.

Round 4 (all round-3 fixes, sync protocol v5 with safe refusals, and the Window menu listing Listening Stats once again) is the first Mac round with no blocker from either grader: Opus 6.7, Codex 8.0 (Typography 8.5, Hierarchy 8.3, Iconography 8.7, Clarity 8.6). Shared: Settings › General clips its help text at the default size, Starred truncates its State cell and Now Playing opens too short (WIN-03); sidebar width not restored (DATA-06, pod-apx.5.51). Opus: menus filed by where the code publishes commands (a File › Current Dialog submenu, Retry and Copy Configuration in View) rather than by object (MENU-01), a by-product of round 3's command audit; sheets drift apart (Create Playlist vs Done, New View enabled with no name, disabled label 1.09:1); the section control jumps 99 pt to Listening Timeline; the Unsubscribe disarm shifts neighbours 7.5 pt; empty Listening Stats. Codex: Welcome and seek fields without visible labels (CTRL-03), indeterminate OPML import progress without a running Cancel (CTRL-08), multi-item drops and slow-drop feedback (DRAG-04, DRAG-06), live settings in Done-only sheets (DLG-07), podcast lookup blocking the window (DLG-08). Both graders noted the then-four owner decisions (APPEAR-02, WIN-05, SET-02, SYS-05) as majors that cap Color & contrast and Platform fit at 6.9, so Overall is capped below 9.0 (8.9 per Codex) while they stand.

**Owner decisions after round 4 (15 Nov).** Brand accent: now follows the Mac convention (brand blue as the AccentColor, used in Multicolor; system accent otherwise), so APPEAR-02 is no longer a retained decision. Appearance setting: kept; SET-02 in the guidelines now allows an app-level Light/Dark choice when following the system is offered and is the default. Bottom player: kept, and WIN-05 kept as Apple's HIG states it, so it remains an accepted capped decision (Platform fit ≤ 6.9, Overall ≤ 8.9). Spotlight: approved, implemented last.

Round 5 grades all round-4 fixes plus the system accent and two bugs the tour caught (labelled fields with no or doubled VoiceOver names; Getting Started missing from Help because a later replacing: .help group removed it). Opus 6.9 (no blocker; Platform fit 8.2 uncapped). Codex 6.8, capped by two blockers that are side effects of round-4 fixes: staged Playlist/Subscription settings can be lost on quit (DATA-01, from making those sheets Save/Cancel) and import Cancel/Retry left the menu bar (MENU-02, from the menu clean-up). Shared major: in Dark the AccentColor `#9DB1FF` is also the selection fill, so white selected text measures 2.06:1 (APPEAR-04, from the accent change). Also: Playlist and Subscription Settings sheets lay out wider than the sheet and clip text (WIN-03/TYPE-05); the View editor's Show limit is a full-width text box (CTRL-04, Opus); context menus keep irrelevant disabled items (PTR-01), the Inspector's Share pull-down (CTRL-06), OPML Finder/Dock entry points and drop placeholders (DRAG-01, DRAG-06), sidebar width (DATA-06) (Codex). Remaining owner caps: WIN-05, SYS-05.

Round 6 grades all round-5 fixes (Dark accent `#3652D0` as a usable selection fill, the Show count field, focused context menus, native Share, settings drafts that survive quit, import commands back in File, sheets that fit) plus one bug the tour caught: the stacked sheet form style hid the View editor's Mentions and rename labels. Opus 6.9 (no blocker; Consistency 6.2 capped by CTRL-01). Codex 6.8 (Typography 8.4, Color 8.5, Iconography 8.2, Clarity 8.0), Platform fit capped at 4.9 by one MENU-02 blocker: a failed Episode drop's Retry has no menu command. Shared major: the Podcast page is taller than the default window, so the sidebar's Views heading slides under the traffic lights and the player bar leaves the window (WIN-03, states 18-22). Opus: sheet controls are not Mac-native under the stacked form style (checkbox labels above detached boxes, a stepper without a value field, Mark All Played as a checkbox; CTRL-01), and All Views is a list of buttons with no selection or keyboard navigation (LIST-07). Codex: Go to Time disables Go without saying why (CTRL-04), sidebar width not restored (DATA-06, pod-apx.5.51), no placeholders for slow drops (DRAG-06, pod-apx.5.73). Remaining owner caps: WIN-05, SYS-05.

Round 7 grades all round-6 fixes (the Podcast page fits the window, native sheet checkboxes with trailing titles, a number field beside the Last days stepper, Mark All Played as a button, Go to Time explains its range, Retry Failed Episode Drop and a focused Edit › Retry, a selectable All Views list). The tour caught the first checkbox fix not taking effect (the sheets' stacked label style also reached toggles); fixed before grading. Neither grader repeats a round-6 blocker or major. Opus 6.9 (no blocker; Consistency 7.0, up from 6.2), Codex 7.6 (no blocker; Typography 8.3, Spacing 8.0, Iconography 8.4, Clarity 8.2). Shared majors: contrast (APPEAR-04: Opus measures empty-state titles at 2.51-3.10:1 and the Server Address value at 3.08:1; Codex measures the Show Description link at 4.10:1 and the selected Settings toolbar label in Dark at about 1.69:1) and sidebar width not restored (DATA-06, pod-apx.5.51). Opus: Add Podcasts opens with focus on Close, not the search field (KEY-04); Hierarchy held by four Play controls for one selected Episode and a blank ~60 pt band above every list. Codex: Playlist sections switch the main content with a segmented control, which the reference table allows only in a toolbar or inspector (CTRL-01); Connection and Automation precede Settings… in the app menu (MENU-01). Remaining owner caps: WIN-05, SYS-05.

Round 8 grades all round-7 fixes (readable empty states, links and Server Address; Playlist sections and Play This Playlist in the toolbar; the blank band above lists removed; sidebar width restored; Add Podcasts focus; Settings… first in the app menu). The tour caught two of those fixes not working before grading: Add Podcasts still focused Close (defaultFocus alone loses when the window opens), and replacing the Settings menu group duplicated SwiftUI's own Settings… item; both fixed. Neither grader found a blocker. Codex 8.5 (Typography 8.8, Hierarchy 8.5, Spacing 8.6, Iconography 8.9, Consistency 8.5, Clarity 8.7, Interaction 8.6), held only by caps: sidebar section headings at about 2.2:1 (APPEAR-04, default macOS rendering that the app can override) and the owner caps. Opus 7.0: the section control in the leading toolbar zone pushes the title from 245 to 688 pt on Playlists and holds Play This Playlist inside its capsule (TOOL-01), and type-select works only in All Views, not the Episode tables, Entries, Subscriptions or Trash (LIST-07, from code). Opus counts the sidebar headings and the search placeholder (3.7-4.0:1) as default system rendering, not app failures. Remaining owner caps: WIN-05, SYS-05.

Round 9 grades all round-8 fixes (Playlist sections centred in the toolbar with the title leading and Play This Playlist among the trailing actions; type-select in every list and table; readable sidebar headings). One of two capture runs hung after opening Settings in Light (main thread unresponsive for 2.5 min); the rerun passed, and the hang is filed as pod-apx.5.89 with logs. Both graders capped Overall at 6.8/6.9 for one shared AX-01 blocker introduced by the round-8 fix: the new two-item Playlist Actions pull-down reached VoiceOver as its symbol name "chevron.pulldown" (Opus also CTRL-06, a two-item menu). Without it Codex scores every category but the capped ones at 8.6-8.8. Codex: the selected Settings pane label in Dark is the deep Dark accent on a grey highlight, about 1.69:1 (APPEAR-04; also flagged in round 7). Opus: Iconography 6.3, Clarity 6.5, Hierarchy 6.6 from cross-screen mismatches (Done/Close/Dismiss, two rename patterns, Add Podcasts empty state off-centre). Remaining owner caps: WIN-05, SYS-05.

**Owner decisions after round 9 (16 Nov).** Dark accent: keep the deep `#3652D0`. It carries white selected-row text at 6.4:1, but macOS also draws the selected Settings tab label in it over a grey highlight (about 1.7:1, Multicolor accent only); no single blue passes both, and a tint override is ignored for that label. Recorded as an accepted capped decision (APPEAR-04 there caps Color & contrast at 6.9, which doesn't lower the 8.9 ceiling WIN-05 already sets). Shortcuts/Siri suggestions (intent donations) and any Spotlight writes: release builds only, like Spotlight indexing.

Round 10 grades the round-9 AX-01 fix (labelled New Playlist… and Playlist Settings… toolbar buttons, with a tour check that every toolbar control has a name). Each grader found a different code-established blocker that caps Interaction & feedback at 4.9. Opus 6.3: Space toggles playback even when Full Keyboard Access focuses a button, checkbox or pop-up, in the window, sheets and Settings (KEY-01; Help even promises it). Codex 6.9 (every uncapped category 8.5-8.8): a failed General Settings choice ("Your draft is kept") and unapplied bulk Download Rules live only in memory and are lost on quit, unlike the journaled sheet drafts (DATA-01). Codex major: Add Podcasts results have no context menu (PTR-01). Opus also notes two rename patterns, Unsubscribe confirmed differently by route, Listening Stats saying "No Listening Yet" beside a Timeline that shows listening, stacked sheet labels, and two code paths that may move content (an Episode drop clearing search; a late error pushing the list). The selected Settings tab label in Dark is recorded by both under the owner's accent decision. Remaining owner caps: WIN-05, SYS-05.

Round 11 grades the round-10 fixes (Space plays only from Library lists, sidebar or window background, so it presses focused controls elsewhere; Add Podcasts result context menu; failed General Settings and bulk Download Rule drafts journaled across quit; Listening Stats says what it counts). The tour's new Space check first failed on reading a checkbox value as a string (a test fix). Neither grader found a blocker, and every remaining major except one is an owner decision. Opus 7.3 (Typography 7.8, Interaction 7.8; Color and Platform fit held at 6.9 by the Dark Settings tab label, WIN-05 and SYS-05): minors only otherwise, chiefly a Playlist toolbar group mixing Playlist, selection and Inspector actions with the Inspector toggle moving on selection, one play symbol for two commands, "Play (Space in Library)" and a bare Edit › Retry in menus, a Now Playing tooltip promising Space there, straight apostrophes, and the long-standing View › Show Sidebar title. Codex 8.5 (Typography 8.7, Hierarchy 8.6, Iconography 8.8, Clarity 8.8): one non-owner major, no placeholders for slow Episode drops (DRAG-06, pod-apx.5.73), which caps Interaction at 6.9. With WIN-05 and SYS-05 standing, Overall can reach at most 8.9.

Round 12 grades the round-11 fixes (placeholders for slow and failed Episode drops, OPML files opened from Finder and the Dock, stable toolbar groups with the Inspector toggle trailing, curled apostrophes and plainer command titles). Both graders found the same one blocker, which caps Platform fit at 4.9 and Overall at 6.9: a failed drop's per-row Remove has no menu-bar equivalent (MENU-02; Retry has one). Opus 6.9 (uncapped about 7.5; Platform fit 7.9 uncapped): one non-owner major, the Inspector action strip, Resume and Chapter buttons have glyph-sized 10–13 pt hit regions (TYPE-04); minors for a 33-character show-notes measure, an untooltipped Subscription Settings gear, "No Subscriptions" suggesting clearing a search that isn't active, long tooltips and mixed-case undo names, Getting Started reappearing inline after its window is closed, and no app links or Share/Services entry. Codex 6.9 (Typography, Hierarchy and Clarity strong): one non-owner major, Add Podcasts is an ordinary window rather than a utility panel that hides when the app deactivates (DLG-08); minors for no About copyright, Undo not revealing restored offscreen rows, no separator before Getting Started in Help, no Service for a selected feed address, and no app links. Owner caps (WIN-05, SYS-05, the Dark Settings tab label) still hold Overall at 8.9 at most.

Round 13 grades the round-12 fixes (Remove Failed Episode Drops in the Episode menu and on Delete, full 28 pt Inspector hit regions, Add Podcasts as a utility panel, and the recurring minors: About copyright, Help separator, tooltips, empty-state copy, Getting Started closing, Undo revealing restored Entries, a wider Inspector). The tour caught three problems before grading: its new hit-region check counted the Inspector scroller's own parts, and the utility panel neither took keyboard focus (panels become key only when clicked) nor hid its zoom button; all fixed. One Dark run timed out reading the Podcast page while the host disk was busy; the rerun on a quiet host passed. Owner stopping rule (17 Nov): stop when both graders reach 8.5 in the same round. For the first time neither grader found a blocker or a non-owner major; the only majors are the owner decisions (WIN-05, SYS-05, the Dark Settings tab label), which cap Platform fit and Color & contrast at 6.9. Opus 7.4 (Typography 7.6, Hierarchy 7.0, Spacing 7.1, Iconography 7.5, Consistency 7.0, Clarity 7.2, Interaction 8.0; Platform fit 8.1 uncapped): the gap is visual and cross-screen. Two accent-blue icon buttons on every Episode row outweigh titles (next-step target, Hierarchy); five toolbar groups on Playlists (TOOL-03); bezel-less secondary buttons in glass sheet footers (APPEAR-10); "Show Description" shown when nothing is hidden (COPY-01); title-case tooltips (COPY-04); and seven inconsistencies (Close/Done/Dismiss, two name-editing patterns with a nested Save, Undo row reserved only on Playlists, All Views density, two date formats, Settings pane styles, explanations shown twice). Codex 7.8 (Typography 8.2, Hierarchy 8.1, Spacing 8.0, Iconography 8.4, Consistency 8.1, Clarity 8.0, Interaction 8.0): minors only, COPY-04 tooltips, SYS-02 Service and SYS-03 app links (the last two stay with pod-apx.5.34).

Round 14 grades the round-13 polish (row actions quiet until hover or selection, inline Name fields in Playlist Settings and Edit View, feedback space reserved on every list, one closing verb, one date format, grouped Automation pane, three toolbar groups, bezelled sheet-footer buttons, sentence-case tooltips). The tour caught one regression before grading: in the new grouped Automation form the MCP switch had no accessible name (fixed, with a tour check that every Settings switch and checkbox is named). No blocker from either grader. Opus 7.3 (Typography 7.6, Hierarchy 7.2, Spacing 7.0, Iconography 7.2, Consistency 7.0, Clarity 7.1, Interaction 7.6): its majors are the owner decisions only; the main non-owner issue is Undo/Redo shown in every sheet and auxiliary window for the last edit anywhere ("Redo Playlist Settings" inside New Playlist; DATA-05), plus about 60 pt of mostly empty space above every list (the status line and the newly reserved feedback row), near-identical Add to a Playlist and Clear on Played glyphs (APPEAR-09), an underlined Show Description that isn't a link (TYPE-07), and Rewind to Here without its ellipsis (COPY-01). Codex 7.9 (Typography 8.5, Hierarchy 8.2, Spacing 8.0, Iconography 8.6, Consistency 8.2, Clarity 8.3, Interaction 8.2): one non-owner major from the round-13 change, both Settings panes forced to a 680 pt viewport so Automation leaves about 500 pt empty (SET-03).

Round 15 grades the round-14 fixes (Settings panes sized to their content, Undo/Redo buttons only in Library windows, sync status and edit feedback in one compact row, no sidebar Clear on Played glyph, plain Show Description, quieter Rewind to Here…, one Play/Pause command, no Close footers on Now Playing and Add Podcasts). The tour caught three regressions before grading, all fixed: Esc no longer closed Now Playing once its footer (which carried the Cancel shortcut) was removed; the Settings content measurement counted the toolbar inset twice, leaving about 120 pt under Automation; and without an upper limit General opened 1040 pt tall, running under the Dock (panes now fit their content up to 680 pt and scroll beyond). No blocker from either grader. Codex 8.5, its first Mac round at the owner's stopping score (Typography 8.8, Hierarchy 8.5, Spacing 8.6, Iconography 8.9, Consistency 8.6, Clarity 8.7, Interaction 8.6), with only the owner majors; its next step is SYS-03 app links, which stays with pod-apx.5.34. Opus 7.5 (Typography 7.6, Hierarchy 7.5, Spacing 7.1, Iconography 8.0, Consistency 7.2, Clarity 7.5, Interaction 8.4; Platform fit 8.3 uncapped): one non-owner major, expanding the Podcast page description pushes the Download Rule pop-up and Episode count into a nested scroller because the whole header is capped at 60% of the window (WIN-03); minors for Getting Started capitalisation (COPY-04) and bare-noun menu items Trash, Subscriptions and All Views (MENU-04); and craft notes on stacked-label sheet forms, empty bands above sheet footers, heading and note styles that differ between sibling surfaces, and Now Playing's title weights.

Round 16 grades the round-15 fixes (only the Podcast description scrolls, so Download Rule and the count stay visible; Mac column forms in sheets; plain Add as the Add to a Playlist default; Now Playing sized to content; Listening Stats units and headings; smaller Inspector placeholder; Show Trash / Show Subscriptions / Show All Views). The tour caught a regression before grading: the custom column layout broke LabeledContent's label-to-control link, so every sheet field lost its accessible name (fixed by naming each control from its row label). It also needed the Podcast table aligned with its header and a longer per-test allowance (the 200% text checks took each appearance past 600 s; pod-apx.5.113). No blocker from either grader. Opus 7.3 (Typography 7.4, Hierarchy 7.2, Spacing 7.1, Iconography 7.6, Consistency 7.2, Clarity 7.4, Interaction 7.9): only owner majors; minors for a 31-character show-notes measure (TYPE-06), mixed label capitalisation in sheet forms (COPY-04) and narrower Podcast table columns after Show Less (APPEAR-11); next step, drop the glass card around footer buttons in sheets other than the View editor. Opus has held between 7.3 and 7.5 for four rounds. Codex 7.8 (Typography 8.5, Hierarchy 8.4, Spacing 8.3, Iconography 8.6, Consistency 8.2, Clarity 8.6): down from 8.5 by one new major, KEY-03 for ⌃⌘S on Show/Hide Sidebar, which caps Interaction at 6.9. ⌃⌘S is the system sidebar binding (SwiftUI SidebarCommands); the app replaces that menu item only for its state-specific title, so this reads as a grader false positive. A code comment now says so.

Round 17 grades the round-16 fixes (Spotlight indexing, `podlist://` Library links and an Add to PodList Service, merged into VM tour copies only; lighter Dark accent text; Unsubscribe disarms on any other interaction; glass footer only on scrolling sheets) and is the first Mac round under UI_Guidelines' era rule (a current build: macOS 26.0 SDK, no opt-out key, captured on macOS 27.2) and its amended KEY-03, which exempts system bindings such as ⌃⌘S. The tour gained two captures the guidelines' capture step asks for: the main window at its minimum size (35) and the Episode list scrolled beneath the toolbar edge and the bottom player (36). Before grading the tour also caught that a hover-only Rewind to Here… can't be shown by XCUITest in the VM (reverted to an always-visible quiet button, pod-apx.5.116) and that the VM refuses Spotlight writes from the ad-hoc-signed build (pod-apx.5.34 stays open). Both graders 6.9, capped by the same blocker: MENU-02, the Show Notes window opens only from the Inspector's Show in Window button, with no menu-bar or context-menu item. Both also found a new major from the minimum-size captures, WIN-03: at 760 pt the Episode column shrinks to nothing and the row's Add and Play buttons draw over the Published date. Opus (Typography 7.2, Hierarchy 7.0, Spacing 6.3, Iconography 7.6, Consistency 6.6, Clarity 7.6, Interaction 8.3; Platform fit 8.1 uncapped, about 7.4 overall without the blocker) also notes COPY-04 ("Sort by", "In your Playlists"), pop-up buttons centred in sheet control columns, and a stale Redo button in the status row. Codex (Typography 8.4, Hierarchy 7.8, Spacing 6.5, Iconography 8.8, Consistency 6.8, Clarity 8.5, Interaction 8.2). Owner decision for round 18: fix only blockers and majors (MENU-02, WIN-03), then record and move on to the Settings hang (pod-apx.5.89), width captures and timing.

Round 18 grades only the round-17 blocker and major fixes: Show Notes in Window in the Episode menu and the row context menu (MENU-02), and an Episode table that keeps 200 pt for titles at the minimum window size, giving way State, then Length, then Published (WIN-03; Episodes, Playlists and Podcast pages). The tour's new minimum-size check first measured wrapped title text instead of the cell and was corrected. Opus 7.4 (Typography 7.6, Hierarchy 7.2, Spacing 6.8, Color 6.9 capped, Iconography 7.8, Consistency 7.2, Clarity 7.4, Platform fit 8.3, Interaction 8.0): no blocker; the only major is the owner-accepted Dark Settings tab label (APPEAR-04); minors TYPE-06 and MENU-04; next step, leading-align pop-ups in sheets. Codex 6.8 (Typography 8.6, Hierarchy 8.2, Spacing 8.3, Iconography 8.8, Consistency 8.2, Clarity 8.5, Platform fit 6.9, Interaction 4.9 capped): a blocker neither grader raised before, AX-01, General Settings' Speed, Appearance, Keep in Trash and Text Size pop-ups and the Volume Boost switch export empty accessible names. It is genuine and was already present in round 17's captures (pod-apx.5.119). Without it Codex would sit near 7.8.

**Mac grading stops here** under the owner's rule (both graders at 8.5 in the same round, or record after round 18). Where it stands: Opus has held 6.9–7.5 since round 11 and Codex 6.8–8.5, moving mostly with whether one cap fires. Accepted owner caps (WIN-05 bottom player, APPEAR-04 Dark Settings tab label) hold Overall at most 8.9. Remaining work is filed as beads (pod-apx.5.119 AX-01, pod-apx.5.120 round-18 minors, pod-apx.5.34 Spotlight not verified in the VM, pod-apx.5.114 Share extension, pod-apx.5.116 hover verification); the next Mac effort is the Settings hang (pod-apx.5.89), half-display width captures and transition timing, which the graders cannot judge from stills.

**Grading resumed after round 18 (owner, 21 Nov).** The goal became both graders above 8.0, with owner decisions on 21 Nov: narrow windows show two panes at a time, tighter two-line Library rows, quieter grey "+" rows in the sidebar, the Inspector shown only with a selection in wide windows, and Close (not Done) in deleted Playlist Settings.

Round 19 grades the narrow-window and Playlist Settings decisions. Both graders 6.9: Opus with one blocker (AX-01, unnamed and doubled names), Codex with three (AX-01, FLOW-03 Undo wiping typed Search text, MENU-02). Round 20 grades those fixes plus the craft pass above: Opus 7.4 (no blocker), Codex 6.9 (DATA-01 Close discarded a deleted Playlist's draft, FLOW-03 Create View save wiping typing, MENU-02 Show Restored Entries). Round 21 adds those fixes, Space on Play/Pause, Show Borders button shapes, Search that keeps its scope and a macOS app icon: Opus 7.6 (no blocker), Codex 6.9 (AX-01 the automatic sidebar toggle said Hide Sidebar when hidden, MENU-02 Open Active Playlist dimmed in Listening Stats). Round 22 adds those fixes and readable grey for the "+" rows and Search scope: Opus 7.3, Codex 6.9 (MENU-02 per-row Retry of a failed drop). Round 23 adds that fix, resizable Podcast columns, an All Views sidebar row, per-Episode drag export and clock input in Go to Time: Opus 7.3 (no blocker), Codex 6.9 (FLOW-03 and DATA-01, both about a synced View update meeting an open Edit View).

The tour caught several regressions before grading in these rounds: doubled and empty VoiceOver names, a container label renaming every toolbar button, a dropped sidebar column width and a missing More menu in the accessibility tree. Timing evidence needed care: the VM shares the Mac with other projects, and the same build measured 30–50% apart between runs. Comparisons between builds use alternating timings-only runs (`scripts/ui-tour.sh --timings`), and the tour now waits for the guest to settle before timing.

**Mac grading stops after round 23** (owner, 23 Nov: one last round, then record and move on). Where it stands: Opus 6.9–7.6 over rounds 19–23, best 7.6; Codex 6.9 in every round, held there each time by a different, real blocker that was fixed the next round. Without blockers, Codex's categories score 8.2–8.7 except those capped at 6.9. Two caps remain in both reports: RESP-01 (Select Episode → Inspector and ⌘, → Settings about 400–600 ms against 200 ms, with the cost after PodList's own code, in SwiftUI layout and drawing) and APPEAR-04 (the owner-accepted Dark Settings tab label). Open findings are filed in pod-apx.5.141; the cross-client sync test is pod-6jf.23.

## Method

- Flow runs: `pnpm --filter @podlist/web ui:flows [outDir]` runs the main tasks on fixed demo data at phone 412×915, zoomed-desktop 720×450 and desktop 1440×900, and writes measurements, screenshot strips, contact sheets and timed runs (`packages/web/ui-flows/README.md`).
- Graders: a fresh agent that hasn't seen earlier rounds, briefed with the app, the owner decisions and the flow run, does the full audit and writes the report. Reports are kept in `docs/ui-grade/`.
- Findings become beads (label `ui-grade`); fixes land as ordinary commits, with flows re-run when a main task changes.
- From round 34 (owner's choice, 8 Nov): two graders a round, both fresh and on the same brief: Opus, and Codex gpt-6.1-sol at high reasoning (report `round-N-codex.md`). Fixes are implemented by Codex gpt-6.1-sol at high reasoning (default service tier).

## Rounds

| Category | Round 1 (7 Nov, Opus) | Round 2 (7 Nov, Opus) | Round 3 (7 Nov, Opus) | Round 4 (7 Nov, Opus) | Round 5 (7 Nov, Opus) | Round 6 (7 Nov, Opus) | Round 7 (7 Nov, Opus) | Round 8 (7 Nov, Opus) | Round 9 (7 Nov, Opus) | Round 10 (7 Nov, Opus) | Round 11 (7 Nov, Opus) | Round 12 (7 Nov, Opus) | Round 13 (7 Nov, Opus) | Round 14 (7 Nov, Opus) | Round 15 (7 Nov, Opus) | Round 16 (8 Nov, Opus) | Round 17 (8 Nov, Opus) | Round 18 (8 Nov, Opus) | Round 19 (8 Nov, Opus) | Round 20 (8 Nov, Opus) | Round 21 (8 Nov, Opus) | Round 22 (8 Nov, Opus) | Round 23 (8 Nov, Opus) | Round 24 (8 Nov, Opus) | Round 25 (8 Nov, Opus) | Round 26 (8 Nov, Opus) | Round 27 (8 Nov, Opus) | Round 28 (8 Nov, Opus) | Round 29 (8 Nov, Opus) | Round 30 (8 Nov, Opus) | Round 31 (8 Nov, Opus) | Round 32 (8 Nov, Opus) | Round 33 (8 Nov, Opus) | Round 34 (8 Nov, Opus) | Round 34 (8 Nov, Codex) | Round 35 (8 Nov, Opus) | Round 35 (8 Nov, Codex) | Round 36 (8 Nov, Opus) | Round 36 (8 Nov, Codex) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Typography | 5.8 | 6.9 | 6.9 | 7.5 | 6.9 | 6.9 | 8.2 | 8.5 | 6.9 | 8.5 | 6.9 | 8.4 | 6.9 | 8.7 | 6.9 | 8.6 | 8.6 | 8.6 | 8.6 | 8.7 | 8.6 | 8.7 | 8.6 | 8.7 | 8.7 | 8.8 | 8.6 | 8.7 | 8.7 | 8.7 | 8.7 | 8.6 | 8.6 | 8.5 | 6.9 | 8.7 | 6.9 | 8.6 | 8.8 |
| Hierarchy | 6.4 | 7.2 | 7.8 | 7.6 | 7.4 | 8.2 | 7.8 | 8.5 | 8.5 | 8.4 | 8.3 | 8.2 | 8.5 | 8.6 | 8.6 | 8.5 | 8.5 | 8.6 | 8.6 | 8.6 | 8.5 | 8.6 | 8.5 | 8.5 | 8.6 | 8.6 | 8.5 | 8.5 | 8.6 | 8.6 | 8.7 | 8.5 | 8.4 | 8.2 | 8.8 | 8.6 | 8.7 | 8.4 | 8.8 |
| Spacing & density | 5.9 | 7.6 | 6.9 | 6.9 | 6.5 | 7.4 | 7.6 | 8.0 | 8.2 | 8.1 | 8.0 | 8.0 | 8.3 | 8.2 | 8.2 | 8.3 | 8.4 | 8.3 | 8.4 | 8.5 | 8.3 | 8.4 | 8.4 | 8.3 | 8.1 | 8.4 | 8.3 | 8.4 | 8.6 | 8.5 | 6.9 | 8.4 | 8.2 | 7.9 | 8.7 | 8.6 | 8.6 | 8.4 | 8.6 |
| Color & contrast | 6.2 | 6.9 | 8.2 | 6.9 | 6.9 | 6.9 | 8.3 | 8.8 | 8.8 | 8.7 | 8.6 | 8.5 | 8.7 | 8.6 | 8.6 | 8.8 | 8.6 | 8.8 | 6.9 | 8.9 | 8.7 | 8.8 | 8.8 | 8.8 | 8.8 | 9.0 | 8.8 | 8.8 | 8.9 | 9.0 | 8.8 | 8.7 | 8.8 | 8.8 | 9.0 | 8.9 | 9.0 | 8.8 | 9.1 |
| Iconography | 5.4 | 6.6 | 8.0 | 7.2 | 7.6 | 8.0 | 8.4 | 8.5 | 8.6 | 8.4 | 8.5 | 8.3 | 8.4 | 8.5 | 8.4 | 8.7 | 8.4 | 8.5 | 8.7 | 8.6 | 8.6 | 8.6 | 8.6 | 8.6 | 8.8 | 8.5 | 8.7 | 8.6 | 8.7 | 8.8 | 8.7 | 8.6 | 8.7 | 8.6 | 8.8 | 8.6 | 8.8 | 8.5 | 9.0 |
| Consistency & polish | 5.3 (stability 6.0) | 7.6 (stability 8.0) | 7.6 (stability 8.6) | 6.8 (stability 6.4) | 6.8 (stability 7.8) | 7.6 (stability 8.0) | 7.6 (stability 8.4) | 7.7 (stability 8.4) | 8.2 (stability 8.6) | 7.9 (stability 8.2) | 7.8 (stability 8.4) | 6.9 (stability 8.3) | 8.4 (stability 9.0) | 8.0 (stability 9.0) | 8.5 (stability 9.2) | 8.3 (stability 8.6) | 8.4 (stability 8.7) | 8.3 (stability 8.8) | 8.4 (stability 8.8) | 8.4 (stability 8.8) | 8.3 (stability 8.4) | 8.4 (stability 8.9) | 8.4 (stability 9.2) | 8.5 (stability 8.8) | 8.3 (stability 8.6) | 8.6 (stability 8.6) | 8.4 (stability 8.8) | 8.4 (stability 9.0) | 8.4 (stability 8.6) | 8.3 (stability 8.6) | 8.4 (stability 8.7) | 8.5 (stability 8.6) | 8.5 (stability 9.1) | 8.4 (stability 8.7) | 6.9 (stability 8.7) | 8.4 (stability 8.4) | 6.9 (stability 8.8) | 8.5 (stability 8.9) | 8.7 (stability 8.8) |
| Clarity | 4.9 | 7.4 | 7.8 | 7.5 | 7.2 | 6.9 | 7.9 | 8.3 | 8.5 | 8.3 | 6.9 | 8.6 | 8.4 | 8.8 | 8.8 | 8.7 | 8.6 | 8.5 | 8.6 | 8.8 | 8.5 | 8.7 | 8.4 | 8.8 | 8.9 | 8.8 | 6.9 | 8.6 | 8.8 | 8.7 | 8.5 | 8.6 | 8.6 | 8.7 | 8.7 | 8.6 | 8.6 | 8.6 | 8.6 |
| Platform fit | 6.8 | 6.7 | 6.9 | 6.9 | 6.9 | 6.9 | 6.9 | 8.7 | 6.9 | 6.9 | 6.9 | 6.9 | 8.8 | 8.7 | 8.9 | 8.8 | 8.7 | 8.8 | 8.8 | 8.8 | 6.9 | 8.7 | 8.7 | 8.8 | 8.7 | 8.8 | 9.0 | 9.0 | 8.7 | 8.7 | 9.0 | 8.8 | 6.9 | 6.9 | 8.2 | 6.9 | 8.3 | 6.9 | 6.9 |
| Interaction & feedback | 5.6 | 6.5 | 6.9 | 6.9 | 6.9 | 4.9 | 6.9 | 6.9 | 6.9 | 6.9 | 6.9 | 8.4 | 8.8 | 6.9 | 4.9 | 6.9 | 8.8 | 8.7 | 8.8 | 6.9 | 8.8 | 6.9 | 8.7 | 6.9 | 6.9 | 6.9 | 8.8 | 6.9 | 6.9 | 6.9 | 8.9 | 4.9 | 8.7 | 6.9 | 4.9 | 8.8 | 4.9 | 6.9 | 4.9 |
| **Overall** | **5.4** | **7.0** | **7.2** | **7.1** | **6.9** | **6.9** | **7.6** | **8.2** | **7.7** | **7.7** | **7.6** | **7.9** | **8.3** | **8.3** | **6.9** | **8.4** | **8.6** | **8.6** | **8.5** | **8.4** | **8.3** | **8.4** | **8.5** | **8.5** | **8.4** | **8.5** | **8.4** | **8.4** | **8.4** | **8.3** | **8.5** | **6.9** | **8.3** | **8.0** | **6.9** | **8.4** | **6.9** | **8.4** | **6.9** |

Round 1: coverage 95.4%; 19 failures (10 major, 9 minor, no blockers). Report: [docs/ui-grade/round-1-baseline.md](docs/ui-grade/round-1-baseline.md); flow summary: [round-1-flow-summary.md](docs/ui-grade/round-1-flow-summary.md). No core element moved unprompted in 51 measured steps; open a Playlist p75 132 ms, Play from here 107 ms.

Graded build: before View detail, Episode row actions and proxied artwork landed (commits c717897, 7f04e17, 05d04d4), so COPY-03's View placeholder is already gone.

Round 2: coverage 97.5%; 19 failures (11 major, 8 minor, no blockers); four categories capped at 6.9 by majors. Report: [docs/ui-grade/round-2.md](docs/ui-grade/round-2.md). Graded build 6db9bb9 (after the round 1 fixes). No core element moved in 72 measured steps; open a Playlist p75 134 ms, Play from here 111 ms.

Round 3: coverage 97.6%; 11 failures (8 major, 3 minor, no blockers); four categories capped at 6.9. Report: [docs/ui-grade/round-3.md](docs/ui-grade/round-3.md). Graded build fd860c3. Core elements within 2 px at all widths; p75 100–118 ms.

Round 4: coverage 98.8%; 10 failures (8 major, 2 minor); five categories held at 6.9 or below. Report: [docs/ui-grade/round-4.md](docs/ui-grade/round-4.md). Graded build 6be414f. The grader probed side paths the flows don't cover (removing rows by keyboard, the drawer's Episode page, right-click), which is where most new failures came from.

Round 5: coverage 96.3%; 10 failures (6 major, 4 minor; one counted once across two IDs). Report: [docs/ui-grade/round-5.md](docs/ui-grade/round-5.md). Graded build 651e1d4, before the View editor, Search and Library screens. Every round's grader is fresh and probes new side paths, so each round finds a new set of majors, and any major caps its categories at 6.9: rounds 2–5 sit at 6.9–7.2. The owner chose (7 Nov): build the designed screens first, then keep grading with fresh graders exactly as before.

Round 6: coverage 94.7%; 14 failures (1 blocker, 9 major, 4 minor). Report: [docs/ui-grade/round-6.md](docs/ui-grade/round-6.md). Graded build 9aa0f2b, the first with every designed screen. The blocker (a rename typed just before leaving the screen was lost) caps Interaction at 4.9; uncapped, most categories are 8.0–8.6.

Round 7: coverage 92.7%; 6 failures (4 major, 2 minor, no blockers). Report: [docs/ui-grade/round-7.md](docs/ui-grade/round-7.md). Graded build c44b5e5 (before the row menus). Platform fit and Interaction are capped at 6.9 by majors; uncapped they are 8.5 and about 8.6, and the grader puts all four majors fixed near 8.3 overall.

Round 8: coverage 87.9%; 4 failures (1 major, 3 minor, no blockers). Report: [docs/ui-grade/round-8.md](docs/ui-grade/round-8.md). Graded build 383fff5. Interaction is capped at 6.9 by one major (focus after a failed Subscribe); uncapped it is about 8.6, and Overall near 8.6.

Round 9: coverage 93%; 7 failures (5 major, 2 minor, no blockers). Report: [docs/ui-grade/round-9.md](docs/ui-grade/round-9.md). Graded build f89dff8. Three categories capped at 6.9 by narrow majors, two of them in the new Library sort; uncapped they are 8.6–8.8, and the grader puts Overall near 8.6 with them fixed.

Round 10: coverage 92.9%; 5 failures (3 major, 2 minor, no blockers). Report: [docs/ui-grade/round-10.md](docs/ui-grade/round-10.md). Graded build c4cadf6. Platform fit and Interaction capped at 6.9; uncapped 8.3 and 8.4, Overall about 8.4. Since round 7 every category without a cap scores 7.9–8.8: each fresh grader finds a few new narrow majors, and each one caps a category.

Round 11: coverage 93.8%; 7 failures (4 major, 3 minor, no blockers). Report: [docs/ui-grade/round-11.md](docs/ui-grade/round-11.md). Graded build a64216b. Four categories capped at 6.9, each by one local defect; uncapped 8.4–8.8.

Round 12: coverage 94.9%; 4 failures (2 major, 2 minor, no blockers). Report: [docs/ui-grade/round-12.md](docs/ui-grade/round-12.md). Graded build e26d615. Consistency and Platform fit capped at 6.9; uncapped about 8.3 and 8.7, Overall about 8.5. Interaction & feedback is uncapped for the first time (8.4).

Round 13: coverage 94%; 1 failure (1 major). Report: [docs/ui-grade/round-13.md](docs/ui-grade/round-13.md). Graded build e619d23. The best round so far: only Typography is capped (WTYPE-02, the Episode action labels at large text); stability 9.0, Platform fit 8.8, Interaction 8.8. About 8.6 with the cap lifted.

Round 14: coverage 91.9%; 3 failures (2 major, 1 minor), one cause: toasts on a layer above the Now Playing drawer. Report: [docs/ui-grade/round-14.md](docs/ui-grade/round-14.md). Graded build 922e506. Only Interaction is capped (about 8.8 uncapped).

Round 15: coverage 91.8%; 2 failures (1 blocker, 1 major). Report: [docs/ui-grade/round-15.md](docs/ui-grade/round-15.md). Graded build 912afee (before b32f87a). The blocker (AX-01: the drawer's pages and every toast are dialogs without a name) caps Interaction at 4.9 and so Overall at 6.9; uncapped about 8.6, with stability 9.2 and Interaction 9.0.

Round 16: coverage 90.8%; 2 failures (1 major, 1 minor). Report: [docs/ui-grade/round-16.md](docs/ui-grade/round-16.md). Graded build 86f674e. The highest so far: only Interaction is capped (KEY-04, focus after Back to Search); about 8.7 uncapped. Every other category is 8.3–8.8.

Round 17: coverage 93.3%; 1 failure (1 minor), no blocker or major for the first time. Report: [docs/ui-grade/round-17.md](docs/ui-grade/round-17.md). Graded build 69e72de. Nothing caps the score: every category is 8.4–8.8, and what stands between it and 9.0 is craft.

Round 18: coverage 93.9%; 2 failures (both minor). Report: [docs/ui-grade/round-18.md](docs/ui-grade/round-18.md). Graded build 8a7318b. No caps again: categories 8.3–8.8. The gap to 9.0 is consistency between screens (insets, widths, settings rows, row actions).

Round 19: coverage 97.0%; 2 failures (1 major, 1 minor). Report: [docs/ui-grade/round-19.md](docs/ui-grade/round-19.md). Graded build bf2bd0c. The major is round 18's own Active Playlist dot, which vanishes in forced colours (Color capped at 6.9; 8.8 uncapped). Every other category is 8.4–8.8.

Round 20: coverage 96.0%; 1 failure (1 major: focus to body after first run's Skip). Report: [docs/ui-grade/round-20.md](docs/ui-grade/round-20.md). Graded build 3aa7f41. Interaction capped at 6.9 (about 8.8 uncapped); Color reaches 8.9. Rounds 19 and 20 were each capped by a regression from the round before: each fix batch now gets its own focus and forced-colour checks.

Round 21: coverage 95.9%; 2 failures (1 major, 1 minor). Report: [docs/ui-grade/round-21.md](docs/ui-grade/round-21.md). Graded build 7bd406d. Platform fit capped at 6.9 by LIST-06 (the tab and sidebar lose their place when an Episode opens from the Library or a Playlist); 8.7 uncapped.

Round 22: coverage 97.9%; 3 failures (2 major, 1 minor). Report: [docs/ui-grade/round-22.md](docs/ui-grade/round-22.md). Graded build 9498706. Interaction capped at 6.9 by WKEY-03 (focus to the page after bulk Mark Played and Mark all Played); about 8.8 uncapped. LIST-06 and FLOW-05 pass; Platform fit back to 8.7.

Round 23: coverage 94.9%; no failures. Report: [docs/ui-grade/round-23.md](docs/ui-grade/round-23.md). Graded build a35c0c1. No cap; Consistency and Clarity lowest at 8.4. What remains is craft.

Round 24: coverage 97.0%; 1 failure (major DATA-06: the Library's sort is forgotten on leaving it). Report: [docs/ui-grade/round-24.md](docs/ui-grade/round-24.md). Graded build 78db0f3. Interaction capped at 6.9 (about 8.9 uncapped); Clarity 8.8, Platform fit 8.8.

Round 25: coverage 90%; 2 failures (major AX-04: on the phone, Entries reorder only by drag; minor CTRL-05: the second tab's "Use here" has no states). Report: [docs/ui-grade/round-25.md](docs/ui-grade/round-25.md). Graded build 93dc44f. Interaction capped at 6.9 (about 8.8 uncapped); Clarity 8.9.

Round 26: coverage 93.8%; 2 failures (major DATA-04: View edits have no visible Undo; minor FLOW-06: the first-run card goes mid-task). Report: [docs/ui-grade/round-26.md](docs/ui-grade/round-26.md). Graded build 26d42f9. Interaction capped at 6.9 (about 8.9 uncapped); Color reaches 9.0.

Round 27: coverage 96.9%; 2 failures (major COPY-02: offline, an Episode that isn't downloaded says only "Couldn't play"; minor TYPE-08: nested quotes in the Mac Undo item). Report: [docs/ui-grade/round-27.md](docs/ui-grade/round-27.md). Graded build d68aaff. Clarity capped at 6.9 (8.6 uncapped); Platform fit 9.0, Interaction 8.8.

Graders now pull in opposite directions on two points: list width (rounds 21–24: fill the window; round 27: cap near 800 px) and Rewind to here (round 24: hide until hover; round 26: show at rest; round 27: hide again). Both stay as they are.

Round 28: coverage 93.9%; 2 failures (major WKEY-04: on the phone an Undo toast covers the focused choice in a sheet; minor COPY-01: three names for each Download Rule). Report: [docs/ui-grade/round-28.md](docs/ui-grade/round-28.md). Graded build 528aab5. Interaction capped at 6.9 (about 8.9 uncapped); Platform fit 9.0, stability 9.0.

Round 29: coverage 91.8%; 2 failures (major WKEY-03: Back or Forward that opens or closes a desktop side panel leaves focus on the page; minor FLOW-07: Add to a Playlist's primary on the left). Report: [docs/ui-grade/round-29.md](docs/ui-grade/round-29.md). Graded build d1791ec. Interaction capped at 6.9 (about 8.8 uncapped); Spacing 8.6.

Round 30: coverage 93.9%; 1 failure (major WDATA-03: clearing a Playlist's name refills the old one, so a rename saves "CommuteBus"). Report: [docs/ui-grade/round-30.md](docs/ui-grade/round-30.md). Graded build a3ff975. Interaction capped at 6.9 (about 8.8 uncapped).

Round 31: coverage 92.8%; 3 failures (major WTYPE-05: a long Playlist name widens the View header past 720 px; minor COPY-04 menu case; minor COPY-03 not-found and empty states without a way on). Report: [docs/ui-grade/round-31.md](docs/ui-grade/round-31.md). Graded build a608153. Spacing capped at 6.9 (about 8.6 uncapped); Interaction 8.9, Platform fit 9.0.

Round 32: coverage 97.0%; 2 failures (blocker DATA-01: an edit typed less than 500 ms before closing or reloading is lost; minor APPEAR-11: empty sidebar headings for a moment while loading). Report: [docs/ui-grade/round-32.md](docs/ui-grade/round-32.md). Graded build 9578b80. Interaction capped at 4.9 and Overall at 6.9 by the blocker; about 8.6 uncapped.

Round 33: coverage 94.9%; 1 failure (major BROWSER-01: on the phone, Back with a popup menu open leaves the screen or closes the drawer with it). Report: [docs/ui-grade/round-33.md](docs/ui-grade/round-33.md). Graded build b0dd3a7. Platform fit capped at 6.9 (8.5 uncapped); stability 9.1.

Round 34, two graders on 2cf1123:
- Opus: 8.0; coverage 94%; 3 majors (WKEY-03: removing a Playlist's last Entry leaves focus on the page; WDATA-01: after a reload the View editor's Name shows the old name and drops what was typed; BROWSER-07: no spelling suggestions in the Mac text menu). Report: [docs/ui-grade/round-34.md](docs/ui-grade/round-34.md).
- Codex (gpt-6.1-sol, high): 6.9; coverage 89.9%; blocker DATA-01 and major WDATA-01 (the New Playlist dialog loses its typed name on reload), major CTRL-08 (directory search has no waiting state), major WTYPE-01 (11 px skip numerals), minor CTRL-05 (Rewind dialog buttons' pressed state). Report: [docs/ui-grade/round-34-codex.md](docs/ui-grade/round-34-codex.md).

Round 35, two graders on 4d7197c:
- Opus: 8.4; coverage 96%; majors SIDE-04 (the Entry open beside a Playlist isn't marked) and LIST-06 (Listening stats and the empty Trash mark no sidebar item or tab); minors APPEAR-11 (the bulk bar pushes the list down as the first row is ticked) and APPEAR-09 (the bulk bar's New Playlist… glyph and order). Report: [docs/ui-grade/round-35.md](docs/ui-grade/round-35.md).
- Codex: 6.9; coverage 90%; blocker DATA-01 with WDATA-01 (dialog drafts are lost when the tab is closed: sessionStorage), majors WTYPE-02 (200% text in a short desktop window: sidebar labels overlap, skip glyphs outgrow their buttons), DATA-04 (Redo after a toast's Undo says "Nothing to redo"), CTRL-04 (the View editor accepts a 60 min–10 min range). Report: [docs/ui-grade/round-35-codex.md](docs/ui-grade/round-35-codex.md).

Round 36, two graders on 48b698d:
- Opus: 8.4; coverage 99%; majors BROWSER-04 (a new tab lands on the "open in another tab" wall; "Use here" ends the first tab's playback without warning; from the ADR 0005 one-tab decision), EDIT-02 (⌘C copies only the focused row with several ticked; Delete does nothing on a focused Entry), DATA-06 (collapsed sections don't survive reload); minors KEY-08 and WCOPY-01 (shortcut reference). Report: [docs/ui-grade/round-36.md](docs/ui-grade/round-36.md).
- Codex: 6.9; coverage 90.9%; blocker DATA-01 and major WDATA-02 (a refused draft write loses the draft silently; found by forcing the storage error), majors BROWSER-06 (Mac row menu overrides selected-text commands), LIST-05 (Stats disclosures collapse on reload). Report: [docs/ui-grade/round-36-codex.md](docs/ui-grade/round-36-codex.md).

## Work list (round 36)

Fixed on 8 Nov by Codex (gpt-6.1-sol, high), reviewed and merged:

- [x] A refused draft write says so with Try again · Mac row menus yield to selected text, links and fields · Search Refine and the Stats disclosures survive a reload · ⌘C copies every ticked row, Delete removes a focused Entry · Space works in the drawer and the shortcut reference is accurate · Stats, Search and checkbox craft.
- Left out: BROWSER-04 (replaced under ADR 0011) and the Android on-screen keyboard (the PWA is being retired).

**Grading is paused here (owner decision, 8 Nov)** until the new clients exist (ADR 0011); each is then graded as its own target.

## Work list (round 35)

Fixed on 8 Nov by Codex (gpt-6.1-sol, high), reviewed and merged:

- [x] Dialog drafts in localStorage, surviving a closed tab · sidebar and skip glyphs hold at 200% text in short windows · Redo works after a toast's Undo · length and date ranges say what's wrong at the field and don't save · the open Entry is marked in a Playlist, distinct from NOW · Listening stats and the empty Trash keep their sidebar and tab selection · the bulk bar replaces the header's actions without moving the list · its count comes first and New Playlist has its own glyph · Listening stats on the shared type scale, plain copy, no empty chart.
- Browser suite: 3 workers and a 10 s expect timeout (it has grown to 144 tests); intermittent keyboard-reorder failures are tracked in pod-ejj.

## Work list (round 34)

Fixed on 8 Nov by Codex (gpt-6.1-sol, high), reviewed and merged:

- [x] Dialog drafts (New Playlist, the Add sheet's New Playlist, Save as View, Add podcasts) come back open after a reload; the View editor's Name and Mentions follow the saved values until typed in · removing the last Entry focuses the heading (page and drawer) · directory search says "Searching…" in reserved space · skip numerals 0.75rem · confirmation buttons have hover and pressed states · Mac text menus offer spelling suggestions and Add to Dictionary.
- Also shipped with this release (owner requests): streaming direct from podcast hosts (ADR 0009), "Can’t reach your PodList server", virtualised long Playlists, Add to a new Playlist, and Listening stats with a permanent listening log (protocol 4, ADR 0010).

## Work list (round 33)

Fixed on 8 Nov:

- [x] BROWSER-01: an open popup menu (a row's ⋯, Speed, Sleep, a right-click menu) is a Back layer of its own, closed by Back as Esc closes it, with focus back on its trigger; the drawer under it stays.
- [x] Keyboard selection: Shift+arrows tick a run from where it started and untick on the way back (selection updates build on the latest state); Enter on a tick box opens the Episode.
- Note: under the full suite's load, sync.spec's setup twice met the rare stuck database (pod-xzj); sync-only runs passed 8 of 9 times.

## Work list (round 32)

Fixed on 8 Nov:

- [x] DATA-01: a typed edit still waiting to save is committed when the page is hidden or closed, and typed edits (Playlist name, View form) are held in a synchronous journal in browser storage until the local database has them; whatever a closed page left there is recorded on the next start. Tested by reloading and closing 100 ms after typing.
- [x] The Playlist name field follows the saved name until it's typed in (so a name recorded on start shows), and keeps what's typed after that.
- Not changed: APPEAR-11 (the sidebar's first 115 ms).
- Two demo servers left by the grader were stopped.

## Work list (round 31)

Fixed on 8 Nov:

- [x] WTYPE-05: the "Next and Last go to" picker is capped (min(14rem, 30vw)) and cuts a long name; the View header's actions wrap · COPY-04: commands in sentence case on the web ("Move to bottom", "Play from here", "Copy link"), title case in the Mac's native menus as the platform has them · COPY-03: "Episode not found" links to the Views, and the empty Playlist's "View" is a link.
- [x] Craft: Play Next and Play Last confirm alike ("Plays next in Default", "Plays last in Default") · ⌘Z puts focus on what comes back, as the toast's Undo does · the bulk bar says which Playlist ("Play Next in Default").

## Work list (round 30)

Fixed on 8 Nov:

- [x] WDATA-03: Playlist settings' Name starts from the saved name once per Playlist, then keeps what's typed, an empty field (with its error) included; the old name is never put back under the cursor.
- [x] The Entries grid: each row's number and artwork are cells · View summaries use the form's words ("At most 30 min") · the shortcut sheet says "Ctrl+Home, Ctrl+End: first or last Episode".

## Work list (round 29)

Fixed on 8 Nov:

- [x] WKEY-03: when Back or Forward only opens or closes a panel (?episode=, ?edit=) and focus falls to the page, it goes to the panel's heading, or back to the row the panel showed · FLOW-07: Add to a Playlist puts its filled Play Next on the right.
- [x] Type-ahead: a space mid-search is part of what's typed ("who s"), not a tick.
- A leftover demo server from a stopped probe was found running and stopped.

## Work list (round 28)

Fixed on 8 Nov:

- [x] WKEY-04: while a sheet or dialog is open, toasts wait behind it (hidden, and not counted in the scroll padding) and come back when it closes; the drawer keeps its own strip · COPY-01: the Download Rule's choices are "Stream", "Download Entries" and "Download every new Episode" everywhere (selects, row menu, phone group headings, a podcast's settings).

## Work list (round 27)

Fixed on 8 Nov:

- [x] COPY-02: offline with the Episode not on this Device, the player says so ("Not downloaded" in the phone bar; in full: "You’re offline, and this Episode isn’t downloaded on this Device. It plays when you’re back online; a downloaded Episode plays now.") with no Try again that can't work, and plays by itself when the connection is back; other failures keep Try again · TYPE-08: the Mac Undo and Redo items put a step's own quotes in single quotes.

## Work list (round 26)

Fixed on 8 Nov:

- [x] DATA-04: a View edit shows the Undo toast every other edit has; changes to one View within 2 s are one step, whose Undo goes back to before the first · FLOW-06: the first-run card stays, ticking its steps, until it's dismissed (Done once a podcast is added).
- [x] Craft: every dialog's × is "Close" (not a second "Cancel"), and confirmations open on Cancel · Rewind to here shows at rest, quiet (no fill) until its row is in hand · the speed menu opens on the speed that's set.
- Not changed: the Trash and the Podcast settings panel widths.

## Work list (round 25)

Fixed on 8 Nov:

- [x] AX-04: below desktop, Entry rows and the drawer's Up next have a ⋯ More menu with Move to Top, Up, Down and Bottom (and, for Entries, Play from Here, Star, Mark Played, Open Episode, Remove, Copy Link), so nothing needs a drag; Move Up and Down are in the desktop right-click menu too · CTRL-05: "Use here" has hover and pressed states and says "Opening here…" while the other tab lets go.
- [x] Craft: empty-state cards and the Search field line up with the content beside them · confirmations have the same × head as other dialogs · Subscribing says so once, where it happened · the Add sheet's last-resort error names what to check · no browser clear × in search fields · list rows drop the far-off chevron on desktop.
- Not changed: forms and the Episode page keep a reading width; the Episode page's desktop back link.

## Work list (round 24)

Fixed on 8 Nov:

- [x] DATA-06: the Library's sort is remembered on this Device and put back (in the address too) when you come back without one.
- [x] Craft: list screens (Views, Playlists, a Playlist, Library, Trash, History and Timeline) fill the main column as a View does; forms and the Episode page keep their reading width · the desktop drawer's two columns are even (28rem each) · Rewind to here is quiet until its row is in hand, and names its moment · the View's panel reads "Up next in Default" (the header's picker says where Next and Last go) · forced colours: the Episode actions are round, with the pressed outline on the circle; one outline on the selected tab · Subscribe at the main-button height · the VIEWS and PLAYLISTS headings lead to their overviews and show as selected there.

## Work list (round 23)

Fixed on 8 Nov:

- [x] New View: "New View", "New View 2"…; a new View left with its default name and every condition at Any goes when it's left, with "Discarded empty View" and Undo.
- [x] Listening Timeline as designed: your own edits (added, moved, removed, marked Played by hand) are recorded on the Playlist (protocol 3, vectors regenerated) and listed with the listening, each with Rewind to here · Positions read "At 22:00 in the Episode", not as a second clock · History and Timeline titles cover Episodes that have left the Playlist.
- [x] One form: removal toasts name the Episode · the confirmation dialog's footer is the same full-width pair as every other dialog's.
- [x] Drawer pages focus their heading, and going back returns focus to the button that opened the page · the last Restore in the Trash focuses the restored Playlist in the sidebar · the phone drawer's three buttons fit one row · the zoomed player title stays on one line.
- Not changed: Unsubscribe keeps its confirmation (it takes the podcast's Episodes out of the Library; making it undoable means re-subscribing, an owner call) · one tab owns the Library (ADR 0005) · wide-desktop content widths.

## Work list (round 22)

Fixed on 8 Nov:

- [x] WKEY-03: after a bulk action takes its rows (and the bar), focus goes to the row now in their place; ⌘Z and the toast's Undo put it on the first row back; Mark all Played stays focusable (aria-disabled) and says when nothing is left · DRAG-01: the OPML tab is a drop area; a file dropped anywhere else is refused, and the Mac window navigates to no file but its setup page.
- [x] APPEAR-11 checked, not reproduced: the lifted row is the row itself (RESUME and progress on a fresh demo); the grader's demo had lost that Position to earlier probes.
- [x] Craft: the row's More button is quiet until the row is in hand, like the actions it stands for · the desktop drawer grows to fit its content · desktop screens opened from another name it on the title line ("Commute › Playlist settings") instead of a back link at the top edge · the target panel's empty state is the dashed card · an empty Active Playlist is badged "Active", not "Paused" · the welcome card only on Views · Search conditions as plain words in the address (`?q=market&played=unplayed&max=30&sort=shortest`; old `f=` links still read).

## Work list (round 21)

Fixed on 8 Nov:

- [x] LIST-06: an Episode keeps the tab and sidebar highlight of the list it was opened from, kept per history entry so a reload keeps it too · FLOW-05: first run's card at the top of the View's list column, level with the panel.
- [x] Craft: the desktop back link sits in the header's top margin, so headings share one height · Add podcasts says every error under its field, in place of the hint, and its Search tab is just "Podcast name" · the Episode panel's five actions in one row (the Episode page keeps seven) · the row menu opens over a row's select and checkbox (Library's Download Rule) · New View lands in its Name field · no Keyboard settings on a touch phone · "‹ Deep Field", not "‹ Podcast", back from an Episode.

## Work list (round 20)

Fixed on 8 Nov:
- [x] WKEY-03 one rule for focus when a control's row goes (lib/focusAfterRemoval.ts): the same control in the next row, else the previous, else the heading; used by first run's Skip, the drawer's Up next Remove and Trash's Restore.
- [x] Craft: Up next in the drawer reorders (drag by pointer or touch; ↑ ↓ on its handle from the keyboard), each move with Undo; back 15 back on the phone bar; the current Entry's Play keeps its shape; the Active dot says so on hover; the welcome card at the content width; an empty Search starts with a card; Timeline intro spacing.
- [x] Checked before grading this time: focus after each new removal path, and forced colours on the new handles and the dot.

## Work list (round 19)

Fixed on 8 Nov:
- [x] APPEAR-03 the Active Playlist dot keeps the text colour in forced colours · APPEAR-11 Entry skeletons take two title lines where titles do.
- [x] Craft: the phone mini-player's title keeps the room (back 15 is in Now Playing on phone widths); the Search refinement is an object in the address (one encoding) and Refine opens when narrowed; duplicate Playlist names are refused, new or renamed; the welcome card sits under the screen's title, with one Add podcasts; detail separators end lines rather than start them; a feed address that isn't a feed marks its field invalid and describes it; Playlist settings without the repeated name; Play and Remove spaced apart.
- [ ] Not done: Mac Go › Back/Forward dimming; the bottom tab's double outline in forced colours; Up next reorder in the drawer.

## Work list (round 18)

Fixed on 8 Nov:
- [x] COPY-03 the Episode screen records where it came from before it renders, so its back link names that View and points to it · WTYPE-01 the queue badge in 12 px.
- [x] Craft: one settings row everywhere (beside its label where the card has room, else full width under it; Playlist settings' Name too); 20 px phone gutters in the View editor and Subscription rows; one tinted Play in Playlist rows; one name, "Next and Last go to"; the Active Playlist shows a dot, a waveform only while it plays; the selected sidebar row has an edge bar; the Feed address tab focuses its field.
- [ ] Not done: one desktop width (Views and Search are wider for their side panel, by design); Up next reorder in the drawer; Add podcasts keeping its text after closing; the phone's player and tabs at 200% text.

## Work list (round 17)

Fixed on 8 Nov:
- [x] BROWSER-03 each Playlist section names itself in the tab.
- [x] Craft: Search is the View form (design R): an unsaved View whose words fill Mentions, narrowed by the form beside the results (Refine under the field on the phone), its conditions in the address, saved whole as a View · forms and Episode detail share a 640 px column, the desktop Episode actions start at the header's edge, and its title matches other screens' · one empty-state form (Up next too), a hint on Add podcasts' Search tab · the phone player's queue badge · Play in view in the drawer on short windows · one settings glyph (the gear) · no ring round the drawer sheet · the row whose menu is open is marked · forced colours keep the scrubber thumb and the player's edge · Mac window titles without "· PodList".
- [x] Found by the flows: the phone player's loading title now reserves the lines the title takes, so the bar holds its height when the catalogue arrives.

## Work list (round 16)

Fixed on 8 Nov:
- [x] KEY-04 Search focuses its field only on a fresh visit; Back returns focus to the Episode opened (the return-focus record now lives in lib/returnFocus.ts) · APPEAR-11 ⌘Z closes the step's own Undo toast.
- [x] Craft: after Play from Up next the drawer is back at its top; phone Library separators run straight; first run has one dismiss; Restore has Undo; the Mac app's Edit › Find (⌘F) opens Search; the Episode screen's back control is a link.
- [ ] Not done: desktop Episode detail alignment and title size; the target Playlist named twice on a desktop View; content widths at 1440; Mac Show/Hide Sidebar and Episode commands in the menu bar.

## Work list (round 15)

Fixed on 7 Nov:
- [x] AX-01 (blocker) the drawer's pages name the dialog by their heading; every toast is named by what it says · WTYPE-02 the Library shows its table only when the columns and a readable name fit at the text's size (measured in rem), else its list; Keep at most and Speed likewise.
- [x] Craft: Trash's buttons say "Restore <Playlist>"; the selected segment is semibold with an edge.
- [x] Already in b32f87a (after the graded build): one phone gutter, link focus rings, forced-colour marks, podcast pages without the repeated name, numbered first-run steps.
- [ ] Not done: desktop Episode action row alignment; Timeline intro edge; row hover actions all icons or all text; phone drawer empty space; Mac idioms (⌘F, Show/Hide Sidebar, window title); icons and sidebar at large text.

## Work list (round 14)

Fixed on 7 Nov:
- [x] WKEY-03 / WKEY-04 / APPEAR-10 with the drawer open, toasts show inside it, in a strip at its foot it keeps free: inside its focus trap, over none of its controls, and in a lighter fill with a border.
- [x] Craft: the desktop drawer's player and Up next share one centred column, and its pages are centred; Download (or Stop, Remove) is in a row's right-click and More menus.
- [ ] Not done: one left edge on the phone; one Play look; toasts across screens; focus ring shape; desktop Episode page alignment; Subscription rows repeat the name; 200% phone facts line; forced colours for NOW and the gear; first-run marks.

## Work list (round 13)

Fixed on 7 Nov:
- [x] WTYPE-02 the Episode actions are 4.25rem columns: one row when all fit at the text's size, else Play centred on its own row with the rest evenly under it (2 + 2, 4, or 3 + 3). This also ends the side panel's 4 + 3.
- [x] Craft: toasts add room under focused rows while shown; Esc on a drawer page steps back a page (a drawer opened straight on Up next closes); the Episode screen's back link says Views when opened directly; ⇧⌘Z in the shortcut sheet; Trash set apart in the sidebar; on the phone the Library's unplayed count shares the name's second line.
- [ ] Not done: desktop drawer layout and Up next reorder; the Timeline's own edits; Search as the View form; first-run checklist as tasks only; phone queue badge; one row affordance across widths; Rewind confirm vs Undo; Mac Help and dimmed Controls; NOW tint. pod-xzj: a rare stuck database open after a reload under heavy load.

## Work list (round 12)

Fixed on 7 Nov:
- [x] LIST-07 a click on a View row puts keyboard focus in it, and with an Episode open the arrows carry it along · CTRL-04 the feed address is judged when you leave the field or press Enter, never mid-address.
- [x] Minors: APPEAR-04 placeholders at the muted text colour (6.6:1) · APPEAR-11 loading Entries have a real row's title and facts lines.
- [x] Owner decision (7 Nov): PodList runs in one tab at a time, so its own row menus drop "Open in New Tab" and keep Copy Link (ADR 0005); screens stay real links.
- [ ] Not done: toast naming; settings layouts; Episode panel actions; shortcut sheet keys; wrapped metadata starting with "·"; drawer focus ring and Up next reorder; Search's form; Trash in the sidebar; first-run marks; icons at 200% text.

## Work list (round 11)

Fixed on 7 Nov:
- [x] BROWSER-04 Playlist sections are links, the current one aria-current="page" · WTYPE-02 the Library table's columns are in rem and it scrolls in its own box at very large text · COPY-02 missing Views, Playlists, Episodes and podcasts say what's likely and lead back · DATA-06 the Subscription settings disclosure is remembered on the Device.
- [x] Minors: APPEAR-11 no welcome card, empty state or "Episode unavailable" while local data is still arriving · CTRL-02 a mixed "select every" box · BROWSER-03 "… not found" tab titles.
- [x] Craft: a toast's Undo says "Undone: …" as ⌘Z does; a View's selection counts only rows still in it; Episode detail's Play becomes Pause while it plays; a listen that didn't move shows one time.
- [ ] Not done: Episode panel actions at 400 px; the desktop drawer's layout; one settings layout; toast tense and naming; Timeline heading spacing; first run on desktop; phone row Play focus.

## Work list (round 10)

Fixed on 7 Nov:
- [x] BROWSER-01 each overlay layer is its own history entry (the router batched two pushes into one), so closing the drawer opened on Up next stays on the screen · WKEY-04 the sidebar keeps focused links clear of the player · WKEY-02 Settings › Keyboard › Single-key shortcuts turns off "/" and Space.
- [x] Minors: FLOW-07 every list screen but a View (which has its panel) ends at 960 px, header actions included · COPY-03 with no podcasts, a View's empty state leads to Add podcasts.
- [x] Craft: Mark all Played is one step with Undo (Entries that Clear on Played let go come back too); toasts wrap; the Played tick reads "✓ Played · …" in one run of text; the Timeline's day headings align; the Add-to-Playlist sheet opens on the chosen Playlist; Playlist settings' tab names the Playlist.
- [x] Found while testing: Back could save the router's scroll-to-top over the list's position before restoring it; a database worker that opened but stayed stuck behind the old page was never retried (the first query is now part of each attempt).
- [ ] Not done: one row action set across Views, Subscriptions and Search; Search's target picker; the phone queue count; the desktop drawer's empty band.

## Work list (round 9)

Fixed on 7 Nov:
- [x] WKEY-03 closing a row's right-click menu returns focus to the row · DATA-06 the Library sort is in the URL · LIST-03 sorting by name reverses · WTYPE-02 the View editor's labels size in rem and fields drop under them; fields and selects have minimum, not fixed, heights · BROWSER-07 the Mac app's ⌘← ⌘→ (and with ⌥) are the page's, outside text fields.
- [x] Minors: CTRL-02 Clear on Played is a plain checkbox · COPY-01 a paused Cursor without a Position reads HERE / "Next:", RESUME only with one.
- [x] Craft: "/" opens Search on every OS; Playlist settings, a Subscription and Trash keep their back link on desktop; the Episode actions fit one row at 320 px.
- [ ] Not done: content widths across screens; the desktop drawer's empty centre; the phone drawer's lone pill; one error place in Add podcasts; Search's View form; OPML drop target; Next/Last icons.

## Work list (round 8)

Fixed on 7 Nov:
- [x] WKEY-03 busy buttons (Subscribe, the confirm dialogs, OPML) stay focusable, so a failure leaves focus in the sheet.
- [x] Minors: COPY-01 one bulk bar ("N selected", ×, the same pill) and "Select" throughout · LIST-04 Search results end at 960 px · APPEAR-11 no Chapter line before the title; loading Entries are inert, with a neutral tile.
- [x] Craft: selects drawn to match fields (system arrow in forced colours); a feed address shows its podcast (title, artwork) before Subscribe, or says inline that it isn't a feed, and Enter subscribes; Back returns focus to the row you opened; Up next lists only now and next; the Episode screen's back link names where it came from and its title is the h1; Settings has a back link on the phone; side panels end at the header's edge; section labels align with their cards; at 200% text Entry actions stack beside the title; the Mac app dims Undo and Redo with nothing to take back (outside text fields); the Library table sorts by Podcast, Unplayed and Downloads.
- [x] Found while testing: a slow database open could leave its worker holding the database while every retry failed (each attempt now has its own scope); the window list no longer scrolls to the top when it mounts after Back.

## Work list (round 7)

Fixed on 7 Nov:
- [x] BROWSER-06 links, fields and selected text in a row keep the browser's menu; on desktop only an Entry's or Subscription's title is a link, and the rest of the row opens it and has the row's menu · WKEY-03 after a toast's Undo focus goes to what it brought back; after Subscribe to "Subscribed"; the Add sheet returns focus to its opener · WDATA-04 Unsubscribe errors stay in their dialog with Try again; a failed copy stays with Try again · START-02 Settings › Help › Show getting started, and the Mac app's Help › Getting Started.
- [x] Minors: FLOW-06 Search keeps its scope line, with the count beside it · APPEAR-10 fields and selects have a 3.6:1 edge.
- [x] Craft: the desktop player title uses its column; Subscription settings fold away below 1024 px; the phone's five Episode actions share one row; one settings row for Settings and Subscriptions; "Subscribed to" names the podcast; a "Next/Last to" label at every width; Switch Playlist is a filled button; the Trash's empty text; History and Timeline as plain rows; Episode detail capped at 44 rem; short windows tighten the header and player.
- [x] The Library as a desktop table (Library C): each podcast's Download Rule in its row, ticked rows changed together from the header with Undo; Keep at most and Speed from 1280 px; the phone keeps the grouped list.

## Work list (round 6)

Fixed on 7 Nov:
- [x] DATA-01 (blocker): a pending rename (Playlist or View name) is saved when the screen closes.
- [x] DATA-04 moving an Entry can be undone · KEY-04 dialogs open on their field · WKEY-03 focus after Edit View, Restore and Back · WDATA-03 / COPY-02 feed address errors inline, with a way forward · WDATA-04 the Undo offer stays until dismissed · BROWSER-05 Ctrl+K left to the browser (⌘K on a Mac) · APPEAR-03 selected segments in forced colors · WTYPE-02 200% text on a phone (no sideways scroll on any measured screen).
- [x] Minors: APPEAR-11 toast closes after Undo · CTRL-05 dialog button states · TYPE-06 line length · TYPE-08 apostrophes.
- [x] Craft: header label at 720 px; desktop Episode detail with Play Next and Play Last; Undo for every reversible edit; the Mac File menu (New Playlist ⌘N, New View ⇧⌘N, Add Podcasts ⇧⌘A); one Settings glyph.
- [x] Found while testing: Back could return a list to the top on a slow machine (the router's scroll reset, and a late focus move); a reload could show "open in another tab" while the old page let go of the database.
- [x] After round 6 (graded in round 7 only if they land before it): one right-click menu for every row (Episodes, Entries with Move to Top and Bottom, Subscriptions with their Download Rule), native in the Mac app; 320 px segments and progress bars; headers and empty states end with the 960 px content; the Add podcasts sheet holds still as results arrive; toasts sit above the Offline strip; the demo searches its fixture feeds instead of iTunes.

## Work list (round 5)

Fixed on 7 Nov, after the designed screens were built (View editor and Search, Library and Subscriptions, Download Rules, Playlist settings, Trash and reordering, History, Listening Timeline and Rewind, Settings, first run):
- [x] WTYPE-05 / WIN-03: rows too narrow for every action get one More actions menu (a container query); titles keep their width.
- [x] BROWSER-06 / BROWSER-08: on desktop the title is a plain link (the browser's link menu, selectable text) and the row's empty space opens the Episode; the app's own menu is desktop-only, so the phone keeps its long-press link menu.
- [x] WKEY-03: when the last row goes, focus goes to the heading; toasts no longer block Esc.
- [x] WTYPE-02: speed and sleep in the desktop bar only when there is room at the text size.
- [x] APPEAR-04: "Turn off" in the sleep menu is readable on the dark player.
- [x] LIST-06: Episode, Search and Settings screens keep their tab selected.
- [x] COPY-01 one word, "Active"; APPEAR-11 no half-filled player on a new Device.
- [x] Craft: ticked rows stay quiet; the header keeps its height when the bulk bar appears; the Mac Go menu has Views, Playlists, Library and Search (⌘1–3, ⌘K) and the app menu Settings (⌘,); the drawer has an edge in forced colors. Undo toasts last 20 s, paused while hovered or focused.

## Work list (round 4)

### Majors
- [x] FLOW-04: Undo shows above the Now Playing drawer.
- [x] FLOW-02: removing a row by keyboard keeps focus in the list.
- [x] APPEAR-04: the drawer's Episode page labels pass contrast; Starred label text passes on light.
- [x] KEY-07: Shift-Space doesn't play or pause.
- [x] WTYPE-04: the desktop row checkbox has a real target, clear of the row link.
- [x] BROWSER-06 / EDIT-05: right-click and ⌘C offer Open in New Tab and Copy Link; native menu in the Mac app; Share on the Episode page.
- [x] BROWSER-04: the "Next and Last go to" panel opens Episodes with links.

### Minors
- [x] APPEAR-11 the drawer's Episode page stays on its Episode after Played · APPEAR-09 Downloaded doesn't use a check.

### Craft gaps
- [x] Two body text steps; dark menus in the drawer; capped Playlist width; phone Playlist rows without the number column or empty tracks; no repeated tiles; one Add icon; desktop layout from 704 px; Mac: no Reload in the shipped app, Redo, Undo names its step; speed and sleep in the desktop bar.

Fixed on 7 Nov (bead pod-6jf.22). Notes: Base UI's modal drawer doesn't block clicks on a toast above it, so raising the toast layer was enough. Focus recovery happens only when the focused control itself has left the page, so clicking empty space never pulls focus back into a list. In the Mac app, Episode rows get a native menu: the shell asks the page what is under the pointer (`data-episode-menu`) and sends commands back as events. Body text is now 15 px and 13 px, with 12 px only for small capitals, keys and badges. The desktop layout starts at 704 px. Flow run 5: no stability failures.

## Work list (round 3)

### Majors
- [x] WKEY-03: Tab stays inside the Add and Keyboard shortcuts dialogs.
- [x] BROWSER-01 / DATA-06: Back and reload keep a View's scroll position.
- [x] WTYPE-02 / WTYPE-05: Playlist rows, the mini-player title and the drawer's times survive 200% text and 320 px.
- [x] WKEY-02: no single-character shortcut that can't be turned off (`?`).
- [x] WDATA-04: the phone's Undo doesn't vanish after 8 s.
- [x] DLG-07: the Add dialog has a way to cancel.

### Minors
- [x] WCOPY-01 Esc closes the panel · PTR-04 player tooltips on focus · TYPE-08 Mac setup apostrophes.

### Craft gaps
- [x] Desktop View: the designed right panel (target Playlist's Up next) and a row hover fill.
- [x] Whole row opens the Episode (phone target).
- [x] Mac shell: File menu (⌘W), Controls menu, View menu order, Episode commands on right-click.
- [x] One meaning per colour; one progress blue.
- [x] Details: no focus ring on launch, "1 Entry", no breaks inside "26 min", px radii, "Up next · 0", live Position in "In your Playlists".
- [x] Playlists: Episode in a side panel on wide screens; the same list keys as Views.

Fixed on 7 Nov (beads pod-6jf.20, .21). Notes: Base UI's dialogs let Tab fall out past their last control, as the drawer did, so all three use `wrapTab`. The router's scroll restoration runs before lists fill in from the local database, so lists restore their own position per history entry (`lib/scrollMemory.ts`). The shortcuts reference moved from `?` to ⌘/ or Ctrl+/. Undo toasts stay until dismissed or replaced. Flow run 4: no stability failures.

## Work list (round 2)

### Majors
- [x] DATA-04 / WDATA-04 (Interaction, lowest): Remove on Playlist Entries and Up next; an undo stack that ⌘/Ctrl-Z walks; the toast stops being the only way back.
- [x] WKEY-03: the drawer holds focus; closing the panel returns focus to the row.
- [x] APPEAR-05: reduced motion cross-fades instead of sliding.
- [x] DATA-06: relaunch reopens the last screen and the "Next / Last go to" target.
- [x] AX-02: the Episode open in the panel has a row tint, a leading bar and `aria-current`.
- [x] BROWSER-01: Back closes one overlay at a time.
- [x] BROWSER-04: modified clicks on titles behave like links.
- [x] BROWSER-06: Mac context menu.
- [x] LIST-07: desktop Episode list keyboarding (one Tab stop, arrows, Space, Enter).
- [x] WTYPE-02: rows and player bars survive 200% text.

### Minors
- [x] FLOW-06 sidebar skeletons · KEY-08 shortcuts reference · PTR-04 tooltips on focus · APPEAR-09 distinct row icons · TYPE-07 no underlined buttons · COPY-04 one wording per term · BROWSER-09 Mac Back/Forward · WTYPE-01 skip numerals ≥ 11 px.

Fixed on 7 Nov (beads pod-6jf.12–.19), with e2e tests for the list keys, focus, Back, undo and relaunch (`e2e/keyboard`, `navigation`, `undo`). Also from the round 2 notes: row actions show on hover, focus or selection and row Play stays quiet, so a View reads as titles; one size for Episode titles; one near-black for the toast and player; the desktop opens on a View rather than repeating the sidebar; "Play Next and Play Last go to". Flow run 3: no stability failures; open a Playlist p75 118 ms, Play from here 100 ms.

## Work list (round 1)

### Majors
- [x] COPY-02 (Clarity, lowest): playback errors in plain words with Try again; "Playlist no longer exists"; a styled not-found page.
- [x] START-01: loading vs empty: no false "No Views yet" / "No Subscriptions yet"; skeleton titles instead of "Episode unavailable" while the catalogue loads.
- [x] FLOW-02: focus dropped after "Play this".
- [x] WKEY-03: focus the new screen's heading on navigation.
- [x] WKEY-04: `scroll-padding-bottom` for the fixed player and tabs.
- [x] WCOLOR-02: focus ring at full strength (6.25:1).
- [x] APPEAR-03: forced-colors boundaries for buttons, progress, selection.
- [x] AX-02: selected tab and Active Playlist shown by more than colour.
- [x] TYPE-05: rem sizes so text follows the browser font size.
- [x] WTYPE-01: no text under 12 px.

### Minors
- [x] CTRL-05 pressed states · PTR-04 tooltips · APPEAR-09 skip glyphs with 15/30 · APPEAR-11 "Playing" while paused · TYPE-07 caps tracking · TYPE-08 curly apostrophes · COPY-01 one vocabulary (Library, Now/Paused, Active) · COPY-03 empty states with a next step · BROWSER-03 page titles.

Fixed on 7 Nov in one batch (beads pod-6jf.4–.11); flow run 2: no stability failures, focus lands on the new screen's heading and stays on the header button. Forced colors and larger font sizes need the round 2 grader to confirm.

### Outside the checklist
- [x] Playlist order drifts between devices (no stored order).
- [x] Phone back link announces itself as the current page.
- [x] Entry time means elapsed on one row and length on the next.
- [x] Phone mini-player lacks back 15.
- [x] Skip link past the desktop sidebar; Space to play or pause.
- [x] Flush the Position on `pagehide` (up to 15 s can be lost).
