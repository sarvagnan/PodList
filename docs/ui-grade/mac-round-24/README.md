# PodList for Mac · Round 24 · 27 December 2026

**The comparable Mac result moved from 7.3 to 6.7 for Opus.** The [December 19 scores of 8.2–8.5](../../../UI-GRADE.md#android-round-41--phone-tablet-and-foldable--19-december-2026) were for Android phone, tablet and foldable. The [November 24 Mac round](../../../UI-GRADE.md#mac-rounds-123) used two reviewers. Its [Opus report](../mac-round-23.md) gave 7.3 and its [Codex report](../mac-round-23-codex.md) gave 6.9. Codex scored several individual visual categories above 8. The reviewer lineup, evidence and coverage changed, so a difference in scores alone cannot measure a product regression.

## What changed

**Search during Undo is the clearest regression.** In November, the reviewer saw “Inflation” and the caret stay in the Search field through delayed Undo. In this round, the field and Inspector button left the visible toolbar **before** Undo finished in Commute at 1,180 pt. This happened in both appearances, twice. At 760 pt, typing “rice” in a View also left the six-row list unfiltered. At 960 pt, the same View showed one result. The captures cannot distinguish a lost keystroke from a stored query that became inaccessible.

The December 21 change `a3854f58` replaced a fixed 168 pt field with a 200 pt field that expands to 260 pt and moved Inspector after Search. It also added the selection observer that reopens the Inspector. The December 19 change `e9b9eeda` introduced the pairing field. These changes predate the 20 performance merges. Between `0e50c00c` and `2cb8fe03` the Apple source changes were confined to EpisodeStore.swift and ViewQuery.swift. This audit did not run a controlled comparison across those merges.

Opus’s largest category change was **Consistency & polish, 7.3 to 4.9**. The previous stability score was partial. The new evidence includes measured movement after a delayed completion. Reviewers judged Overall holistically, with a ceiling of two points above their lowest category. The ceiling was 6.9 for Opus and Neon and 6.7 for Astra. The accepted Dark Settings contrast issue already appeared in November.

## Independent scores

| Measure | [Opus](opus.md) | [Astra](astra.md) | [Neon](neon.md) |
|---|---:|---:|---:|
| Overall | **6.7** | **6.5** | **6.7** |
| Typography | 7.5 | 8.2 | 7.9 |
| Hierarchy | 7.2 | 7.7 | 7.4 |
| Spacing & density | 6.8 | 6.5 | 7.1 |
| Color & contrast | 6.3 | 6.1 | 6.3 |
| Iconography | 7.3 | 8.0 | 8.2 |
| Consistency & polish | 4.9 | 4.9 | 6.3 |
| Stability in both appearances | 4.8 | 4.6 | 5.8 |
| Clarity | 7.2 | 7.2 | 8.0 |
| Platform fit | 6.9 | 4.9 | 6.9 |
| Interaction & feedback | 6.9 | 4.7 | 4.9 |
| Blockers / major / minor | 0 / 5 / 8 | 2 / 8 / 6 | 1 / 7 / 3 |
| Verified / applicable | 93 / 153 | 87 / 150 | 88 / 152 |
| Coverage | 60.8% | 58.0% | 57.9% |

All three reports cover the same 169 IDs exactly once. Unobserved checks reduce coverage without penalizing scores. The previous Mac reviewers reported 96.7% and 90.1% coverage. This round intentionally used a narrower capture sequence and the reviewers differed on how much they could verify from source.

## Reconciliation and priorities

The reviewers agreed on six failed checks. The three major findings were toolbar overflow (TOOL-02), moving controls (FLOW-01) and text contrast (APPEAR-04). The three minor findings concerned truncation (LIST-04), Help capitalization (COPY-04) and a nested playback-speed menu (MENU-05).

1. **Give the secure pairing input a reliable accessible name.** Astra and Neon flagged AX-01. The four Server snapshots show a static caption next to an enabled input with an empty name, including with Show Borders enabled. Opus missed this control. The guide treats that as a blocker. Verify the actual VoiceOver announcement before and after a targeted accessibility change. No layout change is necessary. Tracked in `pod-pgfp`.
2. **Check equivalent menu actions.** Astra failed MENU-02, Opus left it unobserved and Neon passed it. The frozen code supports Astra’s finding. Switch Playlist changes the active queue without requesting playback. Open Playlist navigates and Play This Playlist requests playback. The timer menu also offers presets where the player allows relative steps. Check these operations in the live menu before adding commands. Tracked in `pod-62wv`.
3. **Keep Search visible while typing.** Preserve the requested expansion when there is room. Recheck focus, the actual query, filtered rows and the Inspector toggle in 41b→42b→44 and m08→m09. Use t08→t09 as the working comparison. Tracked in `pod-r5q3`.
4. **Separate intentional selection from restoration.** A click or arrow key should open the Inspector by design. Returning to a list after hiding it also reopened it at all three widths (04→06, t04→t06, m04→m06). During delayed Undo, the selected Entry’s play control moved from x=1,114 to x=844 pt at the same y coordinate in both appearances (42b→44). This late movement is stronger evidence than an intentional pane swap. Tracked in `pod-enj2` and `pod-u28j`.

Preserve the bottom player and the accepted Dark accent. Check other low-contrast secondary text separately. Narrow-window overlap, Show Borders behavior and shortcut conflicts warrant targeted interaction tests. A still image cannot establish whether covered content can be reached by scrolling. The independent scores remain as submitted.

## Evidence and limits

The [shared brief](BRIEF.md) used UI_Guidelines `0c0e8dd`. The original merged app at `2cb8fe03` excluded local fixes and toolbar experiments. The local evidence directory is `podlist-grading/mac-round-24/evidence/`. It contains 178 paired PNGs and accessibility trees, 24,046 measured nodes, menu snapshots, timings, capture drivers and frozen app source. All 457 attachment hashes were checked. Opus and Astra inspected 178 images each. Neon inspected 64. All three analyzed the 178 trees.

The initial drivers stopped at Search after Undo. A repeat captured completion, then stopped at an offscreen sidebar row. Both dedicated width runs completed with explicit scrolling, as did both Show Borders passes. This is not a passing full stock tour. The debug VM returned five samples for each of seven actions per appearance. Ten of 14 measured p75 results exceeded 200 ms, but these timings cannot establish release performance on physical hardware. No product change was made during grading.
