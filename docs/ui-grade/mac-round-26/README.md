# PodList for Mac · Round 26 · 27 December 2026

[Opus](opus.md) moved from 7.3 to 7.5, [Astra](astra.md) from 6.8 to 6.6 and [Neon](neon.md) stayed at 7.4. The panel agreed that the app now keeps the filter and control positions through delayed Undo. None of the independent Overall scores reached 8.

| Measure | Opus | Astra | Neon |
|---|---:|---:|---:|
| Overall | **7.5** | **6.6** | **7.4** |
| Typography | 8.0 | 8.3 | 6.9 |
| Hierarchy | 8.1 | 7.8 | 8.3 |
| Spacing & density | 7.6 | 8.1 | 6.9 |
| Color & contrast | 6.9 | Light 6.8 / Dark 6.1 | 6.9 |
| Iconography | 7.6 | 8.0 | 8.5 |
| Consistency & polish | 7.5 | 6.9 | 7.8 |
| Stability in Light / Dark | 7.8 / 7.8 | 7.5 / 8.2 | 7.8 / 7.8 |
| Clarity | 7.9 | 7.4 | 7.9 |
| Platform fit | 6.9 | 4.9 | 6.9 |
| Interaction & feedback | 6.9 | 4.8 | 6.4 |
| Verified / applicable | 103 / 152 | 90 / 151 | 120 / 154 |
| Coverage | 67.8% | 59.6% | 77.9% |

## Findings

The player’s speed and timer controls grew to 32 × 20 pt. The new capture exercised both pairs of buttons, and the Inspector stayed visible after restoring an Entry. In frame 42 the status row said “Up to date” during a deliberately stalled Undo. Opus flagged that missing progress feedback and the lack of direct sorting from the Published and Length headings.

Astra again found that the Played control exposed a contradictory selected state and that the Episode menu lacked a route to the Podcast. The report also identified missing Settings commands and a potential move on Option-drag. Neon flagged Show Notes clipping at minimum width and several 18.5 pt controls. All reviewers recorded the Dark Settings contrast conflict with the retained brand accent.

## Evidence

The [brief](BRIEF.md) covers the same local source snapshot and capture set for all reviewers. The local folder `podlist-grading/mac-round-26/evidence/` contains 178 paired screenshots and accessibility trees. Four main cases and two supplemental cases passed. The supplemental cases repeated the minimum-width navigation after one scroll in the main driver failed to reach Subscriptions. The Swift suite reported 494 tests including nine skips.

All 14 action and appearance combinations exceeded 200 ms at p75 for the measured result. The debug build ran in a virtual machine under heavy load. Measurements end at the requested result and may miss earlier visual feedback.
