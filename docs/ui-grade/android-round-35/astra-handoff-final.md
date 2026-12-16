# Astra · PodList Android Fold live handoff

**Fold 8.7 · Unfold 8.1 · Combined 8.3 / 10, Strong.** All 22 main-suite changes reached the intended task. Reopening the inner screen near the end of Search left seven titles **21 px (8.6 dp)** lower than before the round trip. A separate follow-up reproduced the defect at **54 px (22.2 dp)**. That cost the reader almost all the visible metadata on the last row. No draft, focus intent, selection or playback position was lost at a settled destination.

## Scope and calibration

I graded continuing an active task when closing and reopening a book-style Android foldable. This is a task supplement for a returning listener, with focused foreground work and background playback. It does not grade the rest of the product. I had no prior PodList review or score exposure in this assessment. I saw the assignment and file names, and used only the supplied evidence for the product.

I read `UI_Guidelines` revision `05ce726`, including CRITIQUE, rubric, core checklist and Android platform fit. Before reviewing PodList I opened **Things 02** and **BBEdit 30**. My visual calibration was 9.4 for Things’ hierarchy, where a selected project, quiet checkboxes and blue headings make a place easy to find again, and 9.1 for BBEdit’s density, where aligned lists retain the settings section, menu and shortcut together. Its faint “click to set” is less clear. Things is the closer posture. Neither image establishes transition behavior. For Android I used the guide’s Calendar foldable comparison for the relationship of source and detail. A contemporaneous live Google-app comparison was unavailable.

The owner’s three destinations **Views, Playlists, Library**, View wording, blue accent and artwork-led players survive the switch. The emulator ran Android 16 API 36, Pixel 9 Pro Fold, SwiftShader, light English, default text, 390 dpi. The current debug build uses Compose Material 3. Exact SDK targets and library versions are unverified. Inner 2076 × 2152 px is about 852 × 883 dp, expanded. Cover 1080 × 2424 px is about 443 × 994 dp, compact.

Evidence root is `podlist-grading/android-35-handoff-final/evidence/`. The supplied `apk.sha256` identifies `629a1c8fed3326102c2f76fe73d9d165c883502594611d8f13f5c3c136908bfa`. The binary is separate. I inspected native PNGs, XML and JSON, both video streams, timestamped frame sheets, event and system logs, capture scripts and `frozen/main`. All 348 entries in the supplied SHA256SUMS verified. I did not run a build or operate a device.

## Live evidence

Eleven recorded round trips cover 11 folds and 11 unfolds. I measured the additional edge trip after my initial assessment and before reading the updated evidence summary. Only `runs/cover-scroll` begins on the cover. All 36 endpoint records show PID 17389 and the same MainActivity window, with the physical display ID changing. The capture script changes display state and dismisses the Android swipe lock, sometimes also waking the screen. There is no intervening app launch or tap in a recorded trip. The native endpoint pairs are the measurement baseline. Times below are seconds in the named stream, whose clock differs from `events.json` and from the other recorder.

### Reading position

I subtracted each scrollable list’s top from the title’s XML top, in native pixels. The inner list spans y 615–1898, the cover 631–1994. A 16 px change in absolute y alone is expected. The guide’s tolerance is 2 dp, or 4.875 px here.

| Search recording | Title | First | Other display | Return |
|---|---|---:|---:|---:|
| workshop-1, workshop-2, workshop-3 | The workshop as a notebook | 147 | 147 | 147 |
| middle | What the Voyager records were for | 311 | 311 | 311 |
| cover-scroll, cover first | What the Voyager records were for | 311 | 311 | 311 |
| end | Repairing a chair, twice | 77 | 98 | 98 |
| end | Lighthouses and public goods | 1199 | 1220 | 1220 |
| edge, additional probe | Repairing a chair, twice | 44 | 98 | 98 |
| edge, additional probe | Lighthouses and public goods | 1166 | 1220 | 1220 |

**Folding.** All six shared full titles in each Workshop run hold their offsets, including Counting galaxies at 334 and Voyager at 738. Inflation stays at 84 in both middle sequences. At the end, the viewport grows by 80 px. The final row plus divider measures 187 px on the cover. Starting at y 1770 on the inner screen, it would finish at 1957, just 59 px beyond the viewport. The cover needs the remaining 21 px to fill the bottom. Its last row ends at 1992 plus the 2 px divider. That adjustment is appropriate.

**Unfolding.** The middle and Workshop positions survive. In `end/{1-inner,2-cover,3-inner}.xml` the Repairing title moves 692 → 729 → 713. All seven titles keep the cover’s adjustment when the original shorter window returns. The original offset demonstrably fits. The last metadata line has 26 px visible initially and 5 px on return above the mini-player, confirmed by the PNG pair. This is a persistent **FLOW-02 major** on return, despite the modest displacement. The same titles remain in view. Ordinary partial rows at a scroll boundary are expected. There was no user scroll during the trip.

**Follow-up probe.** In `edge`, only 26 px of scroll remained, requiring a 54 px adjustment on closing. On return, `edge/raw.mp4` at 20.291 → 20.491 → 20.607 shows the first green artwork tile moving down while “15 Episodes” stays fixed. On a 540 px square decode its top moves y 170 → 175 → 183 while the count stays at 144. Later both shift together with the system inset. The final native image confirms the loss of a previously readable metadata line. This reproduces the same failure at another position.

### Draft, keyboard and Back

In `typing` and `editor-repeat`, all six endpoints have focused **Travel**, a visible keyboard and 15 matching Episodes. In `keyboard-hidden` the same field remains focused with the keyboard down at all three endpoints. The Name box returns exactly to [1093,331]–[2037,490] from [39,347]–[1041,506] on the cover. The count, Discard draft and Create View stay accessible above the settled keyboard. The next condition or “Then” can be sliced by the scrolling viewport. No required response is hidden. Search also retains focus with no keyboard in all seven Search trips. Caret range, composition and typing during the switch are unverified.

The separate `diagnostics/after` and `again` each inject one Android Back key on the inner screen. Each changes IME true → false, keeps the focused Travel field at the same bounds, and logs an IME hide request and `onHidden`. The sheets and videos show the keyboard retracting around 3.2–3.6 s. In `second`, one Back with the keyboard already down leaves New View for Views and the keyboard stays down. This agrees with `AdaptiveFrame.kt`’s keyboard BackHandler. No cover Back, predictive gesture or later reopening of this draft was tested.

**Motion caveat on unfold.** In `typing/raw.mp4` at 23.355, 23.601 and 24.859 the blue Create View button’s top is approximately y 1470 → 1955 → 1220 in inner-screen pixels. The reversal also appears in `display.webm` at 23.823, 24.448 and 25.794, followed by the split keyboard around 26.13. This is a visible moving target. The large reversal does not recur in `editor-repeat`. The field stays present. Gboard logs `RESET_NEW_CONFIGURATION`, then the system reestablishes IME visibility. `ViewEditor.kt` lays out the footer with `imePadding()`. I count the rough transition in polish. Without synchronized inset and app-layout traces I cannot separate the keyboard’s changing geometry from an unsolicited app move for FLOW-01.

### Playback and Library

In `player`, the same Market Hours episode “The long life of a shipping container” remains Entry 2 of 4 in “Default”. The XML shows Pause, 1.0× and elapsed **13:25 → 13:46 → 14:05**. PNGs captured just afterward read 13:26 → 13:48 → 14:06. The art and transport stack on the cover and sit alongside one another inside. Pause returns to [1470,1007]–[1743,1222]. The monogram and 2/4 identify the entry less precisely by sight than the full accessible name. Playback progress is convincing. Silent audio cannot establish gapless sound.

In `library` the cover keeps Deep Field, Ines Okafor, the five Episodes and an unfocused search box. Opening restores the visibly highlighted Deep Field row beside that list. The first and last title tops return to 911 and 1663 px. The mini-player and app navigation remain separate from the final visible controls.

### What the recordings can establish

* **Closing** shows black, keyguard, wallpaper and sometimes a pale empty surface before content. For example `keyboard-hidden/raw.mp4` around 8.57–9.64 and `display.webm` around 9.46–10.54 show a light blank interval. `end` also fades through a pale surface during dismissal. In `player` an old Travel editor and keyboard appear under the lock clock before the player fades in around 13.07 in the emulator stream. Window logs include pause and sleep timeouts. The blank intervals are visible, but the evidence does not identify the layer responsible or show the app behind the lock.
* **Opening** can replay a stale display buffer. Frames from `display.webm` at typing 22.2, keyboard-hidden 22.6, editor-repeat 25.0, player 27.6 and Workshop 1/2/3 at 24.0/24.0/21.174 match pixel for pixel after decoding to 448 × 448 grayscale. They include the same 11:12 clock and Travel editor even in the 11:17 player. The player’s Android recording shows the transport on the expanded canvas at 27.63. This is strong evidence against interpreting that replay as app navigation. In workshop-2 at 25.5 and 28 the cutout and system insets change along with the whole pane.
* `cover-scroll/raw.mp4` crops the expanded pane to the old narrow area. The emulator stream and native `2-inner.png` show the missing detail. The emulator’s square stretch is also a capture effect. I cannot certify uninterrupted rendering between samples or infer hardware latency, physical hinge behavior or sound.

## Coverage and scoring

The inventory is stable across like screens. New View has the count and trailing blue creation action, Search and Library have row actions above the paused mini-player, and the player groups Pause between the skip controls. No competing confirmation, error, Undo, question or blocking app notice appears in the handoffs. No cross-screen mismatch was observed.

Scoped checklist coverage is **8/13 applicable checks (62%)**. Seven pass for the observed task only — FLOW-05, FLOW-06, FLOW-07, CTRL-03, DATA-01, SIDE-04 and WIN-03. One fails on return — FLOW-02, major. Five are N/O — FLOW-01 and APPEAR-11 for attribution during display changes, DATA-06 for relaunch, RESP-01 and RESP-02 for timed hardware trials. FLOW-03 and FLOW-04 are N/A here because no late submission or follow-up requiring an answer was introduced. These counts exclude unrelated app checks. FLOW-02 passes on the fold leg. The major caps return and combined stability and hence polish at 6.9.

Android L1/L2 are Native in the sampled navigation and controls. L4 and B8 are Adapted through the directory, constrained detail and rearranged player. B7 is Adapted with the near-end restoration defect. B1 is Native for the observed Back keys only. No imported platform idiom was apparent. L3 as a whole, L5 and B2–B6 are N/O beyond the default inset and focus evidence. There were no medium-window, dark, enlarged-text, attached-input, process-death, tabletop or physical-device tests.

| Category | Fold | Unfold | Combined | Basis |
|---|---:|---:|---:|---|
| Typography | 8.6 | 8.6 | 8.6 | Titles and secondary lines stay distinct across wraps. Small timer labels take closer reading. |
| Hierarchy | 8.8 | 8.9 | 8.8 | Cover keeps the task first. Source selection returns beside detail. Artwork dominates episode identity. |
| Spacing and density | 8.6 | 8.5 | 8.5 | Both layouts give controls room. Partial condition labels at the footer weaken the edge finish. |
| Color and contrast | 8.4 | 8.4 | 8.4 | Blue marks focus and primary actions, with quiet secondary surfaces. Visual judgment limited to light. |
| Iconography | 8.5 | 8.5 | 8.5 | Distinct skip intervals and Pause survive both arrangements. Queue glyphs are less immediate. |
| Consistency and polish | 8.6 | 6.8 | 6.8 | Stability **8.8 / 6.7 / 6.8**. Strong matching endpoints, near-end return drift and uneven IME settling. |
| Clarity | 8.4 | 8.5 | 8.4 | Draft state and selected podcast are clear. MH and 2/4 alone give limited visual confirmation. |
| Platform fit, partial | 8.9 | 8.4 | 8.6 | Looks 8.7 throughout. Behaves 9.0 / 8.2 / 8.6, weighted twice. |
| Interaction and feedback, partial | 8.8 | 8.3 | 8.5 | Keyboard intent and progress hold. Back is predictable in both trials. Return position falls short. |
| **Overall** | **8.7** | **8.1** | **8.3** | Strong task continuity with a near-end defect reproduced in the extra probe. Combined ceiling 8.8. |

**First improvement.** Preserve the user’s last stable Episode key and offset separately from the cover’s forced end clamp. `PodListScreens.kt` calls `KeepEpisodePosition` in `BrowsingState.kt`, which already attempts a one-window return. Trace its capture, invalidation and restore against actual viewport measurement before changing it. The evidence establishes the residual offset, not which callback lost it. Repeat both starts and require Repairing to return to 77 and 44 px respectively within 2 dp while allowing 98 px on the cover. Verify a deliberate cover scroll supersedes that saved spot.
