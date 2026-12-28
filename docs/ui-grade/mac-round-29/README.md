# PodList for Mac · Round 29 · 27 December 2026

This is the final independent assessment for this pass. The three reports cover the same frozen release build. All scores precede the follow-up fixes.

| Measure | [Opus](opus.md) | [Astra](astra.md) | [Neon](neon.md) |
|---|---:|---:|---:|
| Overall | **7.6** | **6.9** | **7.8** |
| Typography | 8.0 | 8.5 | 7.9 |
| Hierarchy | 7.4 | 8.1 | 8.0 |
| Spacing & density | 7.4 | 8.6 | 8.1 |
| Color & contrast | 6.7 | 6.9 | 6.9 |
| Iconography | 7.6 | 8.4 | 8.5 |
| Consistency & polish | 7.5 | 8.2 | 7.9 |
| Stability in Light / Dark | 8.3 / 8.3 | 8.5 / 8.5 | 8.2 / 8.2 |
| Clarity | 7.6 | 8.1 | 8.4 |
| Platform fit | 8.5 | 4.9 | 6.9 |
| Interaction & feedback | 6.9 | 7.2 | 6.9 |
| Verified / applicable | 116 / 152 | 95 / 152 | 110 / 155 |
| Coverage as reported | 76.3% | 62.5% | 71.0% |

## What the reviewers saw

Astra found a blocker in menu access to infrequent commands missed by the other reviews. Neon measured a 4 × 4.5 pt intersection of the expanded player’s Close and Up Next buttons at 760, 960 and 1,180 pt. Opus measured low icon contrast on All Views in Dark. All three identified low contrast for the selected Dark Settings pane. The owner has chosen to retain the system-drawn selection and brand accent.

The [brief](BRIEF.md) points to the frozen sources and evidence in `podlist-grading/mac-round-29/evidence/`. The Swift run reported 501 tests with nine skips. All four native UI cases passed, including the search shortcut and the menu return that failed in [round 28](../mac-round-28/README.md). The captures contain 188 screenshot and accessibility pairs, 25,035 measured elements and 491 verified attachments. Reviewers report their own image coverage.

The automated tour measured five samples per action in each appearance on a four-CPU, 8 GiB macOS 27.2 virtual machine. The 14 p75 values ranged from 278 to 1,345 ms. Opus and Neon marked the 200 ms response check as failed. Astra left it unobserved because the probes measure result frames and focus. A visible acknowledgment may come earlier. Host load varied and these results do not establish physical Mac latency.

## Follow-up changes outside the graded build

The Controls menu now closes Now Playing and can dismiss a resume offer. Connection can present the existing recovery confirmation. Playback questions queue on their owning window. Secondary-clicking an unselected Episode outlines it temporarily. All Views uses the contrast-aware icon style. Settings and player labels use consistent capitalization.

The player reserves space for Close, screens the margins behind the expanded panel and shows borders on custom title links when requested. The normal layout and retained accent choice stay in place. No follow-up scores were requested.
