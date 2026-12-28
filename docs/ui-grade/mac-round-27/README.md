# PodList for Mac · Round 27 · 27 December 2026

All three reviewers gave layout stability at least 8 in both appearances. Overall scores remained below 8. The slowest measured action was opening New this week from the sidebar. The result appeared at 861 ms in Light and 1,073 ms in Dark at p75.

| Measure | [Opus](opus.md) | [Astra](astra.md) | [Neon](neon.md) |
|---|---:|---:|---:|
| Overall | **7.3** | **6.9** | **7.1** |
| Typography | 7.6 | 8.5 | 7.6 |
| Hierarchy | 7.3 | 8.6 | 8.1 |
| Spacing & density | 7.1 | 8.1 | 7.6 |
| Color & contrast | 6.7 | 6.9 | 6.8 |
| Iconography | 7.3 | 8.4 | 8.2 |
| Consistency & polish | 7.2 | 8.0 | 8.1 |
| Stability in Light / Dark | 8.2 / 8.2 | 8.5 / 8.5 | 8.4 / 8.4 |
| Clarity | 7.8 | 8.1 | 8.2 |
| Platform fit | 8.2 | 4.9 | 6.7 |
| Interaction & feedback | 6.8 | 6.9 | 6.4 |
| Verified / applicable | 103 / 148 | 93 / 153 | 97 / 148 |
| Coverage as reported | 70% | 60.8% | 65.5% |

## Results

The two claims about the Inspector and Episode menu in [round 26](../mac-round-26/README.md) now have direct tests. In 36 regular snapshots of unplayed Episodes, the Played checkbox had value 0 and selected false. Both selected and playing Episodes opened the expected Podcast via the new command. Keyboard focus and the later filter survived delayed Undo.

Astra identified one remaining blocker, covering four missing Settings and recovery commands. Neon and Astra flagged a 10.5–10.75 pt clip at the top of the Details title at 760 × 552 pt. Show Notes now wrapped, but the scroll document still used the height of the unwrapped text. All graders found contrast and latency issues. The selected Dark Settings accent remains an owner choice.

## Evidence and limitations

The [brief](BRIEF.md) points to the frozen debug build and captures under `podlist-grading/mac-round-27/evidence/`. The Swift suite completed with 487 tests run and nine skipped. All four UI cases finished. Dark and both Show Borders cases passed. Light had one timeout waiting for a Search value. The diagnostic, screenshot and tree showed “rice”, focus and one match. The evidence covers 178 pairs, 23,336 measured nodes and 461 verified attachments. The five samples per action per appearance came from a busy Tart guest and measured the result frame. They do not establish release latency or the time of an earlier highlight.
