# PodList for Mac · Round 26 · 27 December 2026

Independently grade the native Mac application in the frozen source and capture set. Preserve the app’s character. Stop after diagnosis and recommendations.

## Independence and calibration

Write only the assigned report in this directory. Do not consult other PodList grades, the other reviewers, issue records, history, or the live checkout’s app code. Disclose any advance exposure. Do not modify the app, run builds, launch a device, use the owner’s Library, access a network service, or delegate. All reviewers receive the same frozen evidence.

Use the local read-only project `~/Documents/UI_Guidelines` at `0c0e8dd`. Follow the full audit in `CRITIQUE.md` through step 5 and its report format. Read the project’s AGENTS and README, rubric, core and Mac checklists, platform fit including era, principles, color, anti-patterns, exemplars, and examples/grades/README.md. Use examples/grades/platform-fit/mac.md, the relevant gallery pages, contrasts, and the implementation and SwiftUI guidance for code checks. Compare like tasks and densities.

Before viewing PodList, open `examples/screenshots/things/02-project-headings.png` and `examples/screenshots/bbedit/30-settings-menus-and-shortcuts.png`. Score both independently on the seven visual categories. Start the report with those 14 numbers. Then compare with the guide’s calibration. Use real reference images to inform the evaluation.

## Task and evidence

Listeners use Subscriptions, saved Views, and Search to find Episodes, manage Playlists, and control playback while browsing. Evaluate a current Mac app. Keep the bottom player, native sidebar and Inspector, branded accent and choice of appearance, and the app’s domain vocabulary. Evaluate how they work. Avoid prescribing a new visual identity or layout.

The owner wants the native, non-customizable toolbar with grouped Playlist controls, leading sidebar, trailing Inspector, status row with screen-scoped Undo, bottom glass player and the current terminology. Narrow windows swap panes. Explicit row clicks, reselection and arrow-key selection should open the Inspector. Returning to a list should respect an Inspector the listener hid. Undo should preserve subsequent navigation and filter changes. Keep the brand accent under Multicolor including the Dark Settings accent, System/Light/Dark choices and glass treatments. Other retained decisions include two-click Unsubscribe, in-place Playlist deletion with Restore and Close, selected-row Rewind to Here, no Mark All Played in Subscription Settings, release-only Spotlight and donations, and MCP off by default. Score the evidence against the guide, including owner decisions and response times. Identify conflicts without proposing to reverse the owner’s decisions.

Use only `podlist-grading/mac-round-26/evidence/` for PodList. Start with README.md, screens.csv and the paired PNG and accessibility files. Images are original, unscaled captures. Use measured window dimensions in points. Read the frozen implementation under apps/apple when behavior cannot be established from the capture. Review each screen’s AX roles, names and values and distinguish a control’s hit region from its visible glyph. Inspect both appearances, the narrowest layout, the middle width and the opening size, including the navigation sequence and keyboard and mouse actions. Assess differences with Show Borders enabled. Cite actual evidence for each observation and identify any omissions.

## Report

1. Frame the app. State the evidence inspected, measured widths, target, era, appearance and settings, the nearest exemplar, and three to five signature elements.
2. Describe recorded flows and p75 measurements with units, sample counts, hardware and limitations. Cite measurement rows or paired captures for stability findings. Build the guide’s cross-screen inventory and list mismatches.
3. Cover every core and Mac checklist ID exactly once in the verdict table. Use pass, fail, N/O or N/A. Include evidence and the checklist severity of each failure, dependency reasons for N/A, totals and coverage. A missing observation is N/O. State how many screenshots and trees you actually examined.
4. Give all ten category scores, including stability by appearance, evidence, anchors, principles and any caps. Score Overall last. Separate observed behavior, implementation risks and preferences.
5. Identify one priority in the guide’s order. Give the likely cause and one to three minimal candidates with measurable outcomes, tradeoffs, affected categories and character preserved. Include any reasons to leave the design as it is. No implementation.
