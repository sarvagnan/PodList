# PodList for Mac · Round 25 · 27 December 2026

The three reviewers scored the same local build above [round 24](../mac-round-24/README.md). The largest change was a working Search field through delayed Undo. The overall scores still range from 6.8 to 7.4.

| Measure | [Opus](opus.md) | [Astra](astra.md) | [Neon](neon.md) |
|---|---:|---:|---:|
| Overall | **7.3** | **6.8** | **7.4** |
| Typography | 7.3 | 8.2 | 8.0 |
| Hierarchy | 7.0 | 7.9 | 7.9 |
| Spacing & density | 6.9 | 6.9 | 6.9 |
| Color & contrast | 6.9 | 6.0 | 6.9 |
| Iconography | 7.5 | 8.2 | 8.3 |
| Consistency & polish | 7.2 | 6.8 | 6.9 |
| Stability in Light / Dark | 7.3 / 7.8 | 6.8 / 6.8 | 6.6 / 7.3 |
| Clarity | 7.3 | 7.6 | 7.4 |
| Platform fit | 8.0 | 4.9 | 6.9 |
| Interaction & feedback | 7.3 | 4.8 | 6.9 |
| Verified / applicable | 85 / 149 | 79 / 149 | 136 / 154 |
| Coverage | 57.0% | 53.0% | 88.3% |

## What reviewers found

All three flagged the 32 × 17 pt player buttons and low contrast on the selected Dark Settings tab. The brand accent remains an owner choice. A separate issue affected narrow windows, where the Search field did not identify its scope.

Astra found two blockers the other reviewers passed. An unplayed Episode had an accessibility label saying Unplayed alongside a selected state. The Episode menu had no equivalent for the Podcast link in the Inspector and Now Playing. The review also identified clipped Show Notes at minimum size. Opus saw the Inspector disappear in one appearance when a restored Entry was revealed.

## Evidence

The [brief](BRIEF.md) and individual reports describe the audit. The frozen local build on `2cb8fe03` is under `podlist-grading/mac-round-25/evidence/`. All four capture cases passed with 164 screenshot and accessibility tree pairs. The Swift suite reported 492 tests including nine skips. The response measurements cover five samples per action per appearance in a debug build inside a Tart guest. Load and virtualization limit comparisons to a release build on physical hardware.
