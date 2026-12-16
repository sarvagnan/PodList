# Astra · PodList on Android Fold

**Closing 8.5 · Opening 7.3 · Combined 7.8 / 10, Strong.** The same task survives in both directions. Opening is less dependable when editing. The focused field shifts again after the two panes appear, and the first Back after the trip can leave the editor while the keyboard is still open. The latter matters most for someone trying to see more conditions without ending the edit.

## Scope and calibration

I graded the live handoff only. Can a returning listener keep reading, listening or naming a View when they close the inner display onto the cover or open the cover into the inner display? Browsing and editing occupy the foreground, with playback able to continue in the background. I had no prior PodList grades, app evidence or comparison build in this session. The brief identified the scenarios and the evidence directory identified this as a fix. I used no other PodList source.

I read the critique procedure, core checklist, rubric and Android fit guidance at UI_Guidelines `05ce726` and viewed both calibration images first. My visual anchors were Things 02 (9.4 hierarchy, the selected project repeats as a clear title above quiet blue sections) and BBEdit 30 (9.2 density, the selected menu and aligned command rows remain easy to track across three columns). Things is closer in posture. The relevant test from BBEdit is whether the added pane helps locate the same object. Neither still can calibrate live motion or Android behavior.

**Test conditions.** The evidence comes from `podlist-grading/android-35-handoff-fix/evidence`. Its `apk.sha256` identifies the debug build as `5674d2df399827e252c26bef8c618ab93f52b68cc055413a44c0200dc6dacc6f`. The binary was outside scope. Android 16 API 36 Pixel 9 Pro Fold emulator, SwiftShader, English, light, default scale at 390 dpi (2.4375 px/dp). Open 2076 × 2152 px (852 × 883 dp), closed 1080 × 2424 px (443 × 994 dp). Current Compose Material 3 app, exact library and build SDK versions unverified. Owner choices retained throughout are Views, Playlists and Library, the term View, blue emphasis and artwork-led players.

## Evidence and cross-screen inventory

I reviewed 12 round trips (12 closes and 12 opens, including one cover-first), 36 native PNG/XML/JSON endpoint sets, both video streams per trip, timestamped frame sequences, event and system logs, the two single-Back controls and the relevant capture and frozen app source. Files below are under `runs/<name>` unless marked otherwise. The scripts in `scripts/suite.py`, `handoff.py` and `recheck.py` make no app control taps during a trip. The native records show the same process 6466 and MainActivity window d1bc9c. Times are local to each recording or log. The pre-recording timer, command clock, raw recorder and display recorder are distinct.

| Task | Inner → cover | Cover → inner |
|---|---|---|
| `player` | Same Default queue, Market Hours entry 2/4, Pause between 15/30, now below artwork. Native PNG clock advances 12:39 → 13:00. | Returns to the side-by-side player at 13:17 with Pause and two entries next. XML taken just before the PNGs gives 12:38 → 12:59 → 13:16 and names the same shipping-container episode. Silent media supports progress and identity only. |
| `library` | Deep Field stays open with all five episodes and Search Episodes unfocused. | Selected stripe and highlight, subscription title, five rows and mini-player return. PNGs match below y=142. |
| Search (six runs below) | Detail takes the cover, the field stays blue, the mini-player and row actions keep their roles. | The Views directory returns alongside the search. Focus and keyboard intent hold. |
| `typing`, `editor-repeat`, `keyboard-hidden` | All keep New View, focused Name “Travel”, 15 matches, Discard draft and blue Create View. Keyboard visible in the first two, absent in the third. | Same final state in all three. The split keyboard returns only when previously shown. In `typing` the settled action bounds end at y=1352 inner and 1585 cover, above Gboard. |
| `dismissed` | This trip **starts at Views root**. “New this week · No matches”, Edit this View and Latest Episodes move below the directory. | The preview moves beside the directory. Raw 22.230–22.851 s shows a loading indicator and Open View before restoring the empty preview and Edit this View. The display stream masks this with the logo. |

No success, error, Undo, blocking app notice or waiting question was triggered. The draft help and match count remain in their respective form and action regions. I found no settled message mismatch. No inference about an in-progress IME composition, arbitrary selection or subsequent typing follows from a blinking caret.

## Where the reader lands

I measured title top minus the scrollable viewport top from each trip’s three XML files and checked the corresponding PNGs. Coordinates are native px. Search remains focused with the keyboard dismissed in all 18 samples. The list begins at y=615 on the inner display and 631 on the cover, so a 16 px screen-coordinate change alone is expected.

| Run and title | Start | Opposite | Return | Interpretation |
|---|---:|---:|---:|---|
| `workshop-1` through `workshop-3`, The workshop as a notebook | 147 | 147 | 147 | All three reproduce 762 → 778 → 762. The preceding episode is already partly scrolled off. |
| `middle`, What the Voyager records were for | 311 | 311 | 311 | 926 → 942 → 926. The title wraps in both layouts. |
| `cover-scroll`, same title, cover first | 311 | 311 | 311 | 942 → 926 → 942. No dependence on starting open. |
| `end`, Repairing a chair, twice | 44 | 98 | 98 | The taller viewport pulls in the preceding row. |
| `end`, Lighthouses and public goods | 1166 | 1220 | 1220 | The last title stays visible but its metadata does not survive the return intact. |

Below y=142, PNGs 1 and 3 in the Workshop and middle runs differ only in a 4 × 60 px caret. The reverse trip is pixel-identical there. In `end` the differences are confined to the list.

**The edge case costs 54 px (22.2 dp).** In `end/1-inner` the last seven rows need 7 × 187 = 1309 px. The viewport is 1283 px, leaving 26 px of the last row past the edge while its text and controls fit. The cover has 1363 px, so exactly 54 px of earlier content must enter to fill it. In `2-cover` the last row ends exactly at y=1994. Opening again preserves that new top anchor. In `3-inner`, the mini-player begins at y=1898 and the last metadata line starts at 1893. Only 5 of its 40 px remain. The two action icons can still be recognized, with their hit regions partially clipped. The reader needs a small scroll to see the date and duration again.

This is a consequence of the range limit on close and keeping the resulting top offset on open. There is no second spontaneous scroll in the observed app frames. I count the loss of context in the round-trip grade. Treating it as a reset or grading the necessary reflow as a late layout shift would misdescribe what the recordings show.

## What happens between displays

**Closing.** The app hands focus to Android's NotificationShade. The swipe lock, media overlay, black intervals and unlock fade obscure the handoff. For example, `workshop-1/events.json` requests state 0 at 2.634 s, dismisses at 6.854 s, retries wake and dismissal at 9.480 s and records MainActivity at 13.339 s. In its `display.webm`, the pale surface from 10.940 s shows no task before faint content appears around 12.048 s. In `player/display.webm` the analogous interval is 13.704–14.319 s. These are visible interruptions around unlock. Neither view identifies which layer owns the blank interval. I leave app responsibility N/O.

**Opening.** The emulator repeatedly shows an old logo buffer. In `workshop-2/display.webm` the clock reads 10:57 → 10:51 → 10:57 at 21.769, 21.851 and 24.053 s. `raw.mp4` already contains the inner Search layout at its own 22.190 s. In `workshop-1/raw.mp4` the apparent directory-only return at 23.143–24.166 s even cuts through the transport, then the full frame returns at 24.431 s. The matching recorder log changes the content width from 481 to 1041. I see no evidence of an app restart or a user-visible detour to Views. What the user could see behind the stale buffer remains unknown.

**The one clear app-controlled shift is horizontal.** In `typing/display.webm` the inner window already shows both panes at 24.820 s. The focused Name outline starts at x=388 of 896 through 25.353 s. The rail then comes in, taking the field to x=454 at 25.560 s and x=472 by 26.024 s, about 80 dp right in the same 852 dp window. No input or keyboard change intervenes. This second movement exceeds 2 dp after a readable layout has been on screen for over 500 ms. I count it once under FLOW-01 on opening. The initial reflow into two panes is expected.

**Keyboard movement is separate.** On close the Create View button moves from y≈780 to 543 of 896 at 10.002–10.119 s. Gboard fills the space by 10.585 s. On open the editor initially appears without the split keyboard. Create View rises from y≈807 to 516 at 27.939–28.046 s when the keyboard returns, over three seconds after the editor first appears. The logs show Gboard requesting `RESET_NEW_CONFIGURATION` in each direction and reporting `onShown` at 937.623 and 954.989 monotonic seconds alongside system control timeouts. The action moves substantially, but stays above the keyboard. I do not assign this platform inset timing to PodList. The early cover blank gap and later split keyboard reduce confidence that someone can resume immediately.

On `editor-repeat`, the keyboard briefly covers the draft actions. The top of the button remains, its label disappears, and Discard draft is obscured in `display.webm` at 26.253, 26.413 and 26.496 s. Both are clear again by 26.582 s. Raw 25.282 → 25.586 s corroborates this. The actions are reachable after IME arrival. In contrast, `keyboard-hidden/display.webm` never shows Gboard, yet the rail still moves Name from x=388 at 23.241 s through 445 at 23.869 s to 472 at 24.178 s. In `editor-repeat` the first exposed inner frame already has the rail.

## One Back after reopening

`scripts/cap.py:250` sends one Android keyevent 4. The argument 3 in `recheck.py` is a pause in seconds. Both controls start with Travel, focused Name and split Gboard on the inner display.

* In `diagnostics/before`, one Back hides Gboard and leaves the focused draft in place. The keyboard is down by 3.277 s. The log records `HIDE_SOFT_INPUT_REQUEST_HIDE_WITH_CONTROL`, fromUser true.
* In `diagnostics/after`, following `editor-repeat`, one Back removes the editor. At 2.422 s the draft is visible, at 2.504 s the root preview loads **above the still-visible keyboard**, and at 3.929 s Views is visible with the keyboard gone. The log records `HIDE_SOFT_INPUT_BY_INSETS_API`, fromUser false. The earlier `typing` → `dismissed` boundary is consistent with this but lacks continuous video.

This fails the expected first-Back behavior in this environment. The dispatch cause remains unresolved. It follows a round trip, so I attach it to the return to the inner screen. The first Back on the cover, predictive gesture Back and actual loss of persisted text after exit are unverified. The script can seed an empty field on re-entry. I don't infer data loss.

## Scoped checklist and Android fit

**Coverage 14/19 applicable checks (74%).** Twelve pass, two fail, five N/O, one N/A. Other workflows and other platforms are outside this supplement.

- Pass in the observed task — FLOW-02 (focus and constrained scroll as measured), FLOW-05/06/07 (aligned pane headers, populated sections, consistent action placement at each width), DATA-01 (live draft only), CTRL-03/07 (persistent labels and stated scope), SIDE-04 (Deep Field), WIN-03 (settled layouts), AX-02 (selection stripe and filled glyphs), TYPE-02 and APPEAR-09 (legible weight and familiar symbols).
- Fail on opening — FLOW-01 major for the late horizontal shift. APPEAR-11 minor for the observed partial footer during IME restoration. The latter describes the composed frame. The app and IME contributions cannot be separated. No blocker observed.
- N/O — FLOW-03 (no competing completion), AX-01 (named controls including Pause and Create View, but the clipped row at y=1867 in `middle/1-inner.xml` exposes an empty clickable node and the dump cannot establish its spoken label), RESP-01/02 and FOOT-02. FLOW-04 N/A since no new answer was required.

L1/L2 Native, L3/L4 Adapted for these windows. The navigation bar becomes a rail and the extra width restores context. L5 and B4–B6 N/O for hinge, peripherals, free windowing and external displays. B2/B3 partial from control labels and live configuration changes. B7 Adapted with the near-end exception, B8 Native. **B1 Foreign in the post-trip Back probe**, N/O on the cover. A current Google comparator was unavailable within the supplied evidence. No physical hinge, dark theme, enlarged type, medium width, process death, sound or hardware response-time claims. The display stream targets 12 fps, and raw frames arrive irregularly. Hidden frames and exact latency remain ungraded.

## Scores out of 10

| Category | Close | Open | Combined | Basis and principle |
|---|---:|---:|---:|---|
| Typography | 8.6 | 8.6 | 8.6 | Wrapped episode titles remain distinct from smaller dates and durations. Tiny timer labels carry less weight. Hierarchy. |
| Hierarchy | 8.6 | 8.8 | 8.7 | Artwork and Pause lead. Restoring a highlighted source beside its detail helps orientation. Content first. |
| Spacing and density | 8.5 | 8.0 | 8.2 | 117 px row buttons equal 48 dp. The returning last row loses its subtitle. Craft. |
| Color and contrast | 8.6 | 8.4 | 8.5 | Workshop cover solid title, metadata and focus label measure 16.27, 8.86 and 6.46 to 1 against #faf8ff. Light only. Accessibility. |
| Iconography | 8.4 | 8.4 | 8.4 | Clear numbered skip controls, less immediate queue icon. Conventions. |
| Consistency and polish | 8.3 | 6.7 | 6.8 | Stability **8.4 / 6.5 / 6.6**. Core content returns, but the late rail takes opening and combined into Competent, capped at 6.9. Stability. |
| Clarity | 8.4 | 8.1 | 8.2 | Draft scope and match count stay explicit. MH and Default alone make visual episode identity less certain. Feedback. |
| Android fit | 8.6 | 7.2 | 7.8 | Looks 8.8 each, Behaves 8.5 / 6.4 / 7.3. (Looks + 2 × Behaves) ÷ 3. Adaptive layouts earn credit, Back costs it. Conventions. |
| Interaction and feedback | 8.3 | 6.6 | 7.2 | Resume preserves intent, but the first Back can dismiss more than intended. User control. |
| **Overall** | **8.5** | **7.3** | **7.8** | Strong for continuity, limited by the editor on return. Holistic judgment, within the weakest-category cap. |

## Priority

Reserve the rail’s 80 dp on the first expanded editor frame. `frozen/main/kotlin/app/podlist/Selection.kt:46–47` puts editing in contextual mode. `PodListScreens.kt:133–139` retains navigation state, and `AdaptiveFrame.kt:95–111` shows the previously hidden navigation through an effect. The repeat without Gboard makes this the best-supported cause of the lateral move. Keep the existing blue field and verify its left edge holds within 2 dp after the first two-pane frame. Separately, trace IME ownership and Back dispatch before changing navigation. The first Back with Gboard visible should leave Travel focused and the second should navigate.

For near-end restoration, `BrowsingState.kt:26–46` tracks the first item and offset. Preserve the pre-clamp anchor across a resize until the user scrolls. Verify both the 147 and 311 px cases and require the last subtitle to return fully in view when it started that way.
