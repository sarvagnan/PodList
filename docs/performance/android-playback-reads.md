# Android playback and large Views

On 18 December 2026 we checked whether playback events made browsing a large View more expensive. A single run on a Boat Pixel 7 emulator with Android 16 and software rendering established where the work ran. It cannot predict scrolling smoothness on a physical device.

## What changed

When a notification reaches the visible route, the app reads the screen on an I/O worker. Publishing the result to both the route cache and directory could compare the same list of Episode rows twice on the main thread. During one playback update those comparisons took 20.6 and 18.9 ms in succession.

The worker now compares the fresh immutable snapshot with the last published snapshot for the same route. If they match, it returns the existing instance. The two observers can then recognize the object immediately. Changes to rows, positions, onboarding state and other fields still propagate. Database reads and revision notifications continue as before.

## Experiment

The diagnostic builds used the round 36 Android sources, with timing around `ScreenData.read` and `ScreenData.equals` and a counter in the database change callback. The second build included the snapshot reuse logic. Both used the same VM, a fresh local fixture with 5,000 Episodes and a saved View matching 4,991. The app played a local silent MP3. Each build ran six 32-second samples. The two scrolling samples each used nine forward and nine backward swipes. We recorded UI trees before and after, logcat events and Android gfxinfo frame statistics.

| Sample | Longest main-thread ScreenData comparison, original | With reuse |
| --- | ---: | ---: |
| Paused scrolling | 0.001 ms | 0.007 ms |
| Playing while scrolling | 20.579 ms | 0.029 ms |
| Mini player | 18.353 ms | 0.016 ms |
| Expanded player | 0.011 ms | 0.013 ms |
| Entries | 25.046 ms | 0.075 ms |
| Episode | 16.679 ms | 0.067 ms |

Both runs showed five background View reads during playing scroll and zero during paused scroll. Entries added a four-row Playlist read, and Episode added a single-row read. Neither of those additional readers ran on the mini or expanded transport alone.

The playing-scroll 95th percentile frame time was 81 ms in both runs. Paused scrolling measured 97 ms in both. The order was fixed and the number of frames varied. This establishes a reduction in expensive main-thread comparisons. A frame-rate or input-latency benefit remains unproven. The diagnostic builds were separate from the frozen UI audit. Local logs and scripts are in `podlist-grading/android-36-perf/`.
